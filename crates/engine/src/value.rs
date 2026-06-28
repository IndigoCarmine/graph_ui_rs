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
    // Future: Molecule(..), Geometry(..) — "anything can flow".
}

impl Value {
    /// Best-effort scalar view. `Scalar` returns itself; other variants `None`.
    pub fn as_scalar(&self) -> Option<f64> {
        todo!("Track A: implement in worktree")
    }

    /// Best-effort 3D-vector view. `Vec3` returns itself; a `Scalar` broadcasts
    /// to `[s, s, s]`; other variants `None`.
    pub fn as_vec3(&self) -> Option<[f64; 3]> {
        todo!("Track A: implement in worktree")
    }

    /// Human-readable, compact representation for the preview panel.
    pub fn pretty(&self) -> String {
        todo!("Track A: implement in worktree")
    }
}
