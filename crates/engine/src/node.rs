//! Node definitions.
//!
//! The `Node` enum is the data each graph node holds. Numeric/math nodes get
//! the pipeline working; `Array` is the showcase node (Blender "Array modifier"
//! style); `Group` wraps an inner graph (a function with I/O); `Custom` embeds
//! Python. The heavier kinds keep their data in their own modules
//! ([`crate::group`], [`crate::custom`]).

use serde::{Deserialize, Serialize};

use crate::custom::CustomNode;
use crate::group::GroupNode;
use crate::value::Value;

/// A node in the graph.
///
/// `PartialEq` is intentionally NOT derived: `Group` embeds an inner
/// `Snarl<Node>` which is not `PartialEq`. Nothing compares nodes by value.
#[derive(Clone, Debug, Serialize, Deserialize)]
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

    // --- extensible node kinds ---
    /// Function/Group node: an inner graph exposed with N inputs / M outputs.
    Group(GroupNode),
    /// A node whose behaviour is a user Python snippet.
    Custom(CustomNode),

    /// Marker used ONLY inside a group's inner graph: yields the group's i-th
    /// external input. (in 0, out 1). Not offered in the top-level palette.
    GroupInput(usize),
    /// Marker used ONLY inside a group's inner graph: its input becomes the
    /// group's j-th external output. (in 1, out 0).
    GroupOutput(usize),
}

impl Node {
    /// Title shown in the node header.
    pub fn title(&self) -> String {
        match self {
            Node::Constant(_) => "Constant".to_owned(),
            Node::Add => "Add".to_owned(),
            Node::Multiply => "Multiply".to_owned(),
            Node::Sin => "Sin".to_owned(),
            Node::MakeVec3 => "Vec3".to_owned(),
            Node::Array { .. } => "Array".to_owned(),
            Node::Output => "Output".to_owned(),
            Node::Group(g) => g.title(),
            Node::Custom(c) => c.title(),
            Node::GroupInput(i) => format!("Group Input {i}"),
            Node::GroupOutput(j) => format!("Group Output {j}"),
        }
    }

    /// Number of input pins.
    pub fn inputs(&self) -> usize {
        match self {
            Node::Constant(_) => 0,
            Node::Add => 2,
            Node::Multiply => 2,
            Node::Sin => 1,
            Node::MakeVec3 => 3,
            Node::Array { .. } => 1,
            Node::Output => 1,
            Node::Group(g) => g.num_inputs(),
            Node::Custom(c) => c.num_inputs(),
            Node::GroupInput(_) => 0,
            Node::GroupOutput(_) => 1,
        }
    }

    /// Number of output pins.
    pub fn outputs(&self) -> usize {
        match self {
            Node::Output => 0,
            Node::Group(g) => g.num_outputs(),
            Node::Custom(c) => c.num_outputs(),
            Node::GroupInput(_) => 1,
            Node::GroupOutput(_) => 0,
            _ => 1,
        }
    }

    /// Default value for input pin `idx` when nothing is wired to it.
    pub fn default_input(&self, _idx: usize) -> Value {
        match self {
            // Additive identity so an unconnected addend doesn't shift the sum.
            Node::Add => Value::Scalar(0.0),
            // Multiplicative identity so an unconnected factor is a no-op.
            Node::Multiply => Value::Scalar(1.0),
            Node::Sin => Value::Scalar(0.0),
            Node::MakeVec3 => Value::Scalar(0.0),
            Node::Array { .. } => Value::Scalar(0.0),
            Node::Output => Value::Scalar(0.0),
            Node::Group(_) | Node::Custom(_) => Value::Scalar(0.0),
            Node::GroupOutput(_) => Value::Scalar(0.0),
            // `Constant` / `GroupInput` have no inputs; unreachable in practice.
            Node::Constant(_) | Node::GroupInput(_) => Value::Scalar(0.0),
        }
    }
}
