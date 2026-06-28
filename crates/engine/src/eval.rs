//! Pull-based graph evaluation.
//!
//! Evaluation is lazy and demand-driven: to display the value at a node you
//! call [`evaluate_input`] (or [`evaluate`] for a specific output pin) and the
//! evaluator walks *backwards* along the wires, computing only what is needed.
//! It caches per-output results within a single evaluation and guards against
//! cycles so a feedback loop in the graph cannot hang the UI.

use egui_snarl::{NodeId, OutPinId, Snarl};

use crate::node::Node;
use crate::value::Value;

/// Evaluate the value produced at a specific output `pin`.
///
/// Walks the graph backwards from `pin`, pulling each upstream input. Caches
/// intermediate results and detects cycles (a node currently being evaluated
/// that is reached again yields a safe default instead of recursing forever).
pub fn evaluate(snarl: &Snarl<Node>, pin: OutPinId) -> Value {
    todo!("Track A: implement in worktree")
}

/// Convenience wrapper used by the GUI preview: evaluate whatever feeds input
/// `idx` of `node`. If the input pin has no wire, the node's
/// [`Node::default_input`] is returned.
pub fn evaluate_input(snarl: &Snarl<Node>, node: NodeId, idx: usize) -> Value {
    todo!("Track A: implement in worktree")
}
