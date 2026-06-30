//! graph_engine — processing engine for the Blender-style node graph.
//!
//! GUI-independent: defines the generic value type that flows along edges
//! ([`Value`]), the node definitions ([`Node`]) and a pull-based graph
//! evaluator ([`evaluate`] / [`evaluate_input`]).
//!
//! Extensible node kinds live in their own modules so additional features can
//! be developed in isolation:
//! - [`group`] — a Function/Group node that wraps an inner graph with N inputs
//!   and M outputs (Blender "node group" style).
//! - [`custom`] — a node that embeds and runs user Python (via pyo3).
//!
//! The crate stays free of any GUI dependency: rendering of these nodes lives
//! in the binary crate (`src/group_ui.rs`, `src/custom_ui.rs`).

pub mod custom;
pub mod eval;
pub mod group;
pub mod node;
pub mod value;

pub use custom::CustomNode;
pub use eval::{evaluate, evaluate_input};
pub use group::GroupNode;
pub use node::Node;
pub use value::{MolAtom, MolData, Value};
