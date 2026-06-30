//! Custom node that embeds user Python.
//!
//! The node holds a Python snippet plus named inputs/outputs. On evaluation the
//! input [`Value`]s are bound as Python variables (by their declared names), the
//! snippet runs, and the variables named by `outputs` are read back and
//! converted to [`Value`]s.
//!
//! Embedding is via pyo3 0.29 with the `auto-initialize` feature (the CPython
//! interpreter spins up on first [`Python::attach`]). `PYO3_PYTHON` is pinned in
//! `.cargo/config.toml`. Value<->Python conversion: `Scalar`<->float,
//! `Vec3`<->a 3-element list, `List`<->list (recursively). The body UI (code
//! editor + a "Run" button that surfaces `Err` text) lives in the binary crate
//! at `src/custom_ui.rs`.

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use serde::{Deserialize, Serialize};

use crate::value::Value;

/// Convert an engine [`Value`] into a Python object: `Scalar` -> float,
/// `Vec3` -> a 3-element list of floats, `List` -> a list (recursively).
fn value_to_py<'py>(py: Python<'py>, v: &Value) -> Result<Bound<'py, PyAny>, String> {
    match v {
        Value::Scalar(f) => Ok(f
            .into_pyobject(py)
            .map_err(|e| e.to_string())?
            .into_any()),
        Value::Vec3([x, y, z]) => Ok(PyList::new(py, [*x, *y, *z])
            .map_err(|e| e.to_string())?
            .into_any()),
        Value::List(items) => {
            let list = PyList::empty(py);
            for it in items {
                list.append(value_to_py(py, it)?).map_err(|e| e.to_string())?;
            }
            Ok(list.into_any())
        }
        // A molecule is exposed to Python as {"atoms": [[sym, [x,y,z]], ...],
        // "bonds": [[i, j], ...]} so snippets can read/measure it.
        Value::Molecule(m) => {
            let atoms = PyList::empty(py);
            for a in &m.atoms {
                let pos = PyList::new(py, a.pos).map_err(|e| e.to_string())?;
                let entry = PyList::empty(py);
                entry.append(a.symbol.as_str()).map_err(|e| e.to_string())?;
                entry.append(pos).map_err(|e| e.to_string())?;
                atoms.append(entry).map_err(|e| e.to_string())?;
            }
            let bonds = PyList::empty(py);
            for (i, j) in &m.bonds {
                bonds
                    .append(PyList::new(py, [*i, *j]).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            }
            let dict = PyDict::new(py);
            dict.set_item("atoms", atoms).map_err(|e| e.to_string())?;
            dict.set_item("bonds", bonds).map_err(|e| e.to_string())?;
            Ok(dict.into_any())
        }
    }
}

/// Convert a Python object read back from the snippet into an engine [`Value`].
///
/// A number becomes a `Scalar`; a list/tuple becomes a `Vec3` when it holds
/// exactly three scalars, otherwise a `List` (recursively). Anything else is an
/// error so the caller can report which output was unconvertible.
fn py_to_value(obj: &Bound<'_, PyAny>) -> Result<Value, String> {
    // A plain number (note: a bool would also extract as 1.0/0.0; acceptable).
    if let Ok(f) = obj.extract::<f64>() {
        return Ok(Value::Scalar(f));
    }
    // A sequence: extract each element generically, then classify.
    if let Ok(seq) = obj.extract::<Vec<Bound<'_, PyAny>>>() {
        let items: Vec<Value> = seq
            .iter()
            .map(py_to_value)
            .collect::<Result<_, _>>()?;
        if items.len() == 3
            && let (Some(a), Some(b), Some(c)) =
                (items[0].as_scalar(), items[1].as_scalar(), items[2].as_scalar())
        {
            return Ok(Value::Vec3([a, b, c]));
        }
        return Ok(Value::List(items));
    }
    Err(format!(
        "value '{}' is not a number or list",
        obj.str().map(|s| s.to_string()).unwrap_or_default()
    ))
}

/// A node whose behaviour is a user-authored Python snippet.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomNode {
    /// Display name.
    pub name: String,
    /// The Python source. Reads variables named by `inputs`, assigns variables
    /// named by `outputs`.
    pub code: String,
    /// Names of the input pins / Python input variables.
    pub inputs: Vec<String>,
    /// Names of the output pins / Python output variables.
    pub outputs: Vec<String>,
    /// Last execution error (for the body UI). Not serialized.
    #[serde(skip)]
    pub last_error: Option<String>,
}

impl Default for CustomNode {
    fn default() -> Self {
        Self::new_default()
    }
}

impl CustomNode {
    /// A fresh Python node: `result = a + b`.
    pub fn new_default() -> Self {
        Self {
            name: "Python".to_owned(),
            code: "# inputs: a, b   ->   outputs: result\nresult = a + b\n".to_owned(),
            inputs: vec!["a".to_owned(), "b".to_owned()],
            outputs: vec!["result".to_owned()],
            last_error: None,
        }
    }

    pub fn title(&self) -> String {
        self.name.clone()
    }

    pub fn num_inputs(&self) -> usize {
        self.inputs.len()
    }

    pub fn num_outputs(&self) -> usize {
        self.outputs.len()
    }

    pub fn input_name(&self, i: usize) -> &str {
        self.inputs.get(i).map(String::as_str).unwrap_or("in")
    }

    pub fn output_name(&self, j: usize) -> &str {
        self.outputs.get(j).map(String::as_str).unwrap_or("out")
    }

    /// Execute the snippet against `inputs`, returning one value per declared
    /// output (or an error string).
    ///
    /// Each input is bound as a Python variable named by `self.inputs[i]`, the
    /// snippet runs, and each variable named by `self.outputs[j]` is read back.
    /// A missing output variable, an unconvertible value, or any Python error
    /// (syntax/runtime) yields `Err(message)`.
    pub fn run(&self, inputs: &[Value]) -> Result<Vec<Value>, String> {
        let code = std::ffi::CString::new(self.code.as_str()).map_err(|e| e.to_string())?;

        Python::attach(|py| {
            let locals = PyDict::new(py);

            // Bind every declared input by name (missing values default to 0).
            for (i, name) in self.inputs.iter().enumerate() {
                let v = inputs.get(i).cloned().unwrap_or(Value::Scalar(0.0));
                let obj = value_to_py(py, &v)?;
                locals.set_item(name.as_str(), obj).map_err(|e| e.to_string())?;
            }

            // Run the snippet (globals=None so it uses a fresh module dict).
            py.run(code.as_c_str(), None, Some(&locals))
                .map_err(|e| e.to_string())?;

            // Read back each declared output variable, in order.
            let mut out = Vec::with_capacity(self.outputs.len());
            for name in &self.outputs {
                let obj = locals
                    .get_item(name.as_str())
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("output '{name}' was not assigned by the snippet"))?;
                let value = py_to_value(&obj)
                    .map_err(|e| format!("output '{name}': {e}"))?;
                out.push(value);
            }
            Ok(out)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_add() {
        let node = CustomNode::new_default(); // code: result = a + b
        let out = node
            .run(&[Value::Scalar(2.0), Value::Scalar(3.0)])
            .expect("run ok");
        assert_eq!(out, vec![Value::Scalar(5.0)]);
    }

    #[test]
    fn vec3_roundtrip() {
        let node = CustomNode {
            name: "v".into(),
            code: "result = [a[0] + 1, a[1], a[2]]".into(),
            inputs: vec!["a".into()],
            outputs: vec!["result".into()],
            last_error: None,
        };
        let out = node
            .run(&[Value::Vec3([1.0, 2.0, 3.0])])
            .expect("run ok");
        assert_eq!(out, vec![Value::Vec3([2.0, 2.0, 3.0])]);
    }

    #[test]
    fn list_roundtrip() {
        // A non-3 list comes back as a List of scalars.
        let node = CustomNode {
            name: "l".into(),
            code: "result = [x * 2 for x in a]".into(),
            inputs: vec!["a".into()],
            outputs: vec!["result".into()],
            last_error: None,
        };
        let out = node
            .run(&[Value::List(vec![
                Value::Scalar(1.0),
                Value::Scalar(2.0),
            ])])
            .expect("run ok");
        assert_eq!(
            out,
            vec![Value::List(vec![Value::Scalar(2.0), Value::Scalar(4.0)])]
        );
    }

    #[test]
    fn multiple_outputs_in_order() {
        let node = CustomNode {
            name: "m".into(),
            code: "s = a + b\nd = a - b".into(),
            inputs: vec!["a".into(), "b".into()],
            outputs: vec!["s".into(), "d".into()],
            last_error: None,
        };
        let out = node
            .run(&[Value::Scalar(10.0), Value::Scalar(4.0)])
            .expect("run ok");
        assert_eq!(out, vec![Value::Scalar(14.0), Value::Scalar(6.0)]);
    }

    #[test]
    fn syntax_error_is_err() {
        let node = CustomNode {
            name: "bad".into(),
            code: "result = ".into(),
            inputs: vec![],
            outputs: vec!["result".into()],
            last_error: None,
        };
        assert!(node.run(&[]).is_err());
    }

    #[test]
    fn runtime_error_is_err() {
        let node = CustomNode {
            name: "rt".into(),
            code: "result = 1 / 0".into(),
            inputs: vec![],
            outputs: vec!["result".into()],
            last_error: None,
        };
        assert!(node.run(&[]).is_err());
    }

    #[test]
    fn missing_output_is_err() {
        let node = CustomNode {
            name: "miss".into(),
            code: "x = 1".into(),
            inputs: vec![],
            outputs: vec!["result".into()],
            last_error: None,
        };
        let err = node.run(&[]).unwrap_err();
        assert!(err.contains("result"), "error should name the output: {err}");
    }
}
