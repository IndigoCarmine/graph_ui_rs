//! Node definitions.
//!
//! The `Node` enum is the data each graph node holds. Numeric/math nodes get
//! the pipeline working today; `Array` is the showcase node (Blender "Array
//! modifier" style) that replicates its input, and is deliberately generic so
//! it will later replicate molecules/geometry too.

use serde::{Deserialize, Serialize};

use crate::value::Value;

/// A node in the graph.
///
/// CONTRACT (locked for both tracks): the GUI builds widgets and pins from
/// `inputs`/`outputs`/`title`, and the evaluator computes results per variant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Node {
    /// Constant scalar source. Holds its editable value. (in 0, out 1)
    Constant(f64),
    /// a + b. (in 2, out 1)
    Add,
    /// a * b. (in 2, out 1)
    Multiply,
    /// sin(a). (in 1, out 1)
    Sin,
    /// (x, y, z) -> Vec3. (in 3, out 1)
    MakeVec3,
    /// Replicate the single input `count` times, accumulating `offset` each
    /// step (Blender "Array modifier" style) -> `Value::List`. (in 1, out 1)
    Array { count: usize, offset: [f64; 3] },
    /// Sink that triggers evaluation and displays the incoming value. (in 1, out 0)
    Output,
}

impl Node {
    /// Title shown in the node header.
    pub fn title(&self) -> &'static str {
        todo!("Track A: implement in worktree")
    }

    /// Number of input pins.
    pub fn inputs(&self) -> usize {
        todo!("Track A: implement in worktree")
    }

    /// Number of output pins.
    pub fn outputs(&self) -> usize {
        todo!("Track A: implement in worktree")
    }

    /// Default value to use for input pin `idx` when it has no wire connected.
    ///
    /// The GUI edits these defaults in place (e.g. `DragValue`s on unconnected
    /// pins); the evaluator falls back to them.
    pub fn default_input(&self, idx: usize) -> Value {
        todo!("Track A: implement in worktree")
    }
}
