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
use crate::value::{MolData, Value};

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

    // --- supramolecular assembly nodes (backed by build_md_rs) ---
    /// Load a monomer from an XYZ or MOL2 file. (in 0, out 1 = Molecule)
    LoadMonomer { path: String },
    /// Pre-orient the input molecule using three reference atom indices
    /// (`build_md_rs::pre_coordinate`). (in 1, out 1)
    PreCoordinate { top: usize, side: usize, other: usize },
    /// Arrange `n` copies of the input on a circle of diameter `size`, each
    /// tilted by `angle` (`make_rosette`). (in 1, out 1)
    Rosette { n: usize, size: f64, angle: f64, degree: bool },
    /// Stack `n` layers of the input along z (spacing `length`, twist `angle`,
    /// helical `slip`) — `make_oligorosette`. (in 1, out 1)
    OligoRosette { n: usize, length: f64, angle: f64, slip: f64, degree: bool },
    /// Blender "Array modifier" for molecules: replicate `n` times accumulating
    /// a linear `offset` + `euler_deg` rotation per copy (`FastStruct`). (in 1, out 1)
    MolArray { n: usize, offset: [f64; 3], euler_deg: [f64; 3] },
    /// Sink: the molecule to display in the 3D viewport. (in 1, out 0)
    MoleculeOutput,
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
            Node::LoadMonomer { .. } => "Load Monomer".to_owned(),
            Node::PreCoordinate { .. } => "Pre-Coordinate".to_owned(),
            Node::Rosette { .. } => "Rosette".to_owned(),
            Node::OligoRosette { .. } => "Oligo Rosette".to_owned(),
            Node::MolArray { .. } => "Mol Array".to_owned(),
            Node::MoleculeOutput => "Molecule Output".to_owned(),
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
            Node::LoadMonomer { .. } => 0,
            Node::PreCoordinate { .. }
            | Node::Rosette { .. }
            | Node::OligoRosette { .. }
            | Node::MolArray { .. }
            | Node::MoleculeOutput => 1,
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
            Node::MoleculeOutput => 0,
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
            // Molecule-consuming nodes default an unwired input to an empty geometry.
            Node::PreCoordinate { .. }
            | Node::Rosette { .. }
            | Node::OligoRosette { .. }
            | Node::MolArray { .. }
            | Node::MoleculeOutput => Value::Molecule(MolData::default()),
            // `Constant` / `GroupInput` / `LoadMonomer` have no inputs; unreachable.
            Node::Constant(_) | Node::GroupInput(_) | Node::LoadMonomer { .. } => Value::Scalar(0.0),
        }
    }
}
