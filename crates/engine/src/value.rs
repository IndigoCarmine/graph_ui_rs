//! The generic value that flows along graph edges.
//!
//! Designed to be extensible: today it carries scalars, 3D vectors and lists,
//! but the whole pipeline (especially the `Array` node and the evaluator) stays
//! generic so that a future `Molecule(..)` / `Geometry(..)` variant can be
//! "arrayed" exactly like numbers — the project's stated end goal of arranging
//! molecules à la Blender's Array modifier.

use serde::{Deserialize, Serialize};

/// A value passed between nodes.
///
/// CONTRACT (do not change the shape without updating both tracks): the GUI
/// (`src/app.rs`) matches on these variants to pick pin colors and render the
/// preview, and the evaluator produces them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    /// A single number.
    Scalar(f64),
    /// A 3D vector / point.
    Vec3([f64; 3]),
    /// An ordered collection (e.g. the output of an `Array` node). May nest.
    List(Vec<Value>),
    /// A molecular geometry — atoms (symbol + position) plus optional bonds.
    /// This is the value that flows through the supramolecular-assembly nodes
    /// (`Rosette`, `OligoRosette`, `MolArray`, …): "anything can flow", and a
    /// molecule is just another payload the pipeline arrays and transforms.
    Molecule(MolData),
}

/// One atom of a [`MolData`]: a chemical symbol and a position (Å, the XYZ unit).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MolAtom {
    pub symbol: String,
    pub pos: [f64; 3],
}

/// A self-contained molecular geometry that flows along graph edges.
///
/// Deliberately decoupled from `build_md_rs`'s concrete molecule types so that
/// [`Value`] stays `Clone + PartialEq + Serialize`. The evaluator converts to
/// `build_md_rs::XyzMolecule` to run the assembly builders, then flattens the
/// result back into a `MolData`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MolData {
    pub atoms: Vec<MolAtom>,
    /// Atom-index pairs. Usually empty (the assembly builders don't track
    /// bonds); the viewer infers display bonds by distance.
    pub bonds: Vec<(usize, usize)>,
}

impl MolData {
    pub fn len(&self) -> usize {
        self.atoms.len()
    }
    pub fn is_empty(&self) -> bool {
        self.atoms.is_empty()
    }
}

/// Format a number compactly: drop a trailing ".0" and superfluous zeros so
/// `5.0` prints as `5` and `3.14` stays `3.14`.
fn fmt_num(s: f64) -> String {
    if s == s.trunc() && s.is_finite() {
        // Integral value: print without a fractional part.
        format!("{}", s as i64)
    } else {
        // Trim trailing zeros from a fixed-precision rendering.
        let mut t = format!("{:.4}", s);
        while t.ends_with('0') {
            t.pop();
        }
        if t.ends_with('.') {
            t.pop();
        }
        t
    }
}

/// Format a 3-vector as "(x, y, z)" using [`fmt_num`] per component.
fn fmt_vec3(v: &[f64; 3]) -> String {
    format!("({}, {}, {})", fmt_num(v[0]), fmt_num(v[1]), fmt_num(v[2]))
}

impl Value {
    /// Best-effort scalar view. `Scalar` returns itself; other variants `None`.
    pub fn as_scalar(&self) -> Option<f64> {
        match self {
            Value::Scalar(s) => Some(*s),
            _ => None,
        }
    }

    /// Best-effort 3D-vector view. `Vec3` returns itself; a `Scalar` broadcasts
    /// to `[s, s, s]`; other variants `None`.
    pub fn as_vec3(&self) -> Option<[f64; 3]> {
        match self {
            Value::Vec3(v) => Some(*v),
            Value::Scalar(s) => Some([*s, *s, *s]),
            _ => None,
        }
    }

    /// Borrow the molecular geometry, if this value is a `Molecule`.
    pub fn as_molecule(&self) -> Option<&MolData> {
        match self {
            Value::Molecule(m) => Some(m),
            _ => None,
        }
    }

    /// Human-readable, compact representation for the preview panel.
    pub fn pretty(&self) -> String {
        match self {
            Value::Scalar(s) => fmt_num(*s),
            Value::Vec3(v) => fmt_vec3(v),
            Value::List(items) => {
                let mut out = format!("[{} items]", items.len());
                const CAP: usize = 4;
                let shown = items.len().min(CAP);
                if shown > 0 {
                    let parts: Vec<String> =
                        items[..shown].iter().map(|v| v.pretty()).collect();
                    out.push(' ');
                    out.push_str(&parts.join(", "));
                    if items.len() > CAP {
                        out.push_str(", …");
                    }
                }
                out
            }
            Value::Molecule(m) => {
                format!("Molecule ({} atoms, {} bonds)", m.atoms.len(), m.bonds.len())
            }
        }
    }
}
