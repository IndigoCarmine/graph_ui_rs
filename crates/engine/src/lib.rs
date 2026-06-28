//! graph_engine — processing engine for the Blender-style node graph.
//!
//! GUI-independent: defines the generic value type that flows along edges
//! ([`Value`]), the node definitions ([`Node`]) and a pull-based graph
//! evaluator ([`evaluate`] / [`evaluate_input`]).
//!
//! This crate is the "Track A" half of the project; the GUI ("Track B") lives
//! in the root binary crate and depends only on the public API re-exported
//! here.

pub mod eval;
pub mod node;
pub mod value;

pub use eval::{evaluate, evaluate_input};
pub use node::Node;
pub use value::Value;
