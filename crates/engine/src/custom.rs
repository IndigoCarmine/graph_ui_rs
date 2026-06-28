//! Custom node that embeds user Python.
//!
//! The node holds a Python snippet plus named inputs/outputs. On evaluation the
//! input [`Value`]s are bound as Python variables (by their declared names), the
//! snippet runs, and the variables named by `outputs` are read back and
//! converted to [`Value`]s.
//!
//! STUB (Track D): replace [`CustomNode::run`] with a real pyo3 implementation
//! (the repo is already verified to build & embed Python via pyo3 0.29 —
//! `Python::attach(|py| { let l = PyDict::new(py); l.set_item(name, v)?;
//! py.run(code_cstr, None, Some(&l))?; ... })`; add `pyo3` with the
//! `auto-initialize` feature to `crates/engine/Cargo.toml`; `PYO3_PYTHON` is
//! pinned in `.cargo/config.toml`). Implement Value<->Python conversion
//! (Scalar<->float, Vec3<->list/tuple of 3, List<->list). Keep the
//! `run(&self, &[Value]) -> Result<Vec<Value>, String>` signature — the
//! evaluator depends on it. The body UI (code editor + a "Run" button that
//! surfaces `Err` text) lives in the binary crate at `src/custom_ui.rs`.

use serde::{Deserialize, Serialize};

use crate::value::Value;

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
    /// STUB: returns zeros. Track D replaces this with pyo3 execution.
    pub fn run(&self, _inputs: &[Value]) -> Result<Vec<Value>, String> {
        Ok(vec![Value::Scalar(0.0); self.outputs.len()])
    }
}
