//! Function / Group node: a node that holds an *inner* graph and exposes it as
//! a single node with N inputs and M outputs (like Blender's node groups).
//!
//! The inner graph is a normal [`Snarl<Node>`]. Two marker nodes wire the
//! boundary:
//! - [`Node::GroupInput(i)`] is a source inside the group that yields the
//!   group's i-th external input.
//! - [`Node::GroupOutput(j)`] is a sink inside the group whose incoming value
//!   becomes the group's j-th external output.
//!
//! Evaluation of a group is implemented in [`crate::eval`] (it has the
//! recursion machinery); this module owns the data model and is GUI-free.
//! The body UI (the "dive in to edit" button and I/O editor) lives in the
//! binary crate at `src/group_ui.rs`.
//!
//! NOTE (Track C): flesh out I/O management (add/remove/rename inputs &
//! outputs, keeping the marker nodes in `inner` consistent with `inputs` /
//! `outputs`). Keep field names `inner`, `inputs`, `outputs` — the evaluator
//! reads them directly.

use egui_snarl::{InPinId, OutPinId, Snarl};
use serde::{Deserialize, Serialize};

use crate::node::Node;

/// A group / function node: an inner graph presented as one node.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GroupNode {
    /// Display name shown in the node header and breadcrumb.
    pub name: String,
    /// The encapsulated sub-graph.
    pub inner: Snarl<Node>,
    /// External input names; `inputs.len()` == the group's input-pin count and
    /// the valid index range for `Node::GroupInput(i)` markers.
    pub inputs: Vec<String>,
    /// External output names; `outputs.len()` == the group's output-pin count
    /// and the valid index range for `Node::GroupOutput(j)` markers.
    pub outputs: Vec<String>,
}

impl Default for GroupNode {
    fn default() -> Self {
        Self::new_default()
    }
}

impl GroupNode {
    /// A fresh group with one input and one output wired straight through, so a
    /// newly-created group already evaluates (passes its input to its output).
    pub fn new_default() -> Self {
        let mut inner = Snarl::new();
        let gin = inner.insert_node(Default::default(), Node::GroupInput(0));
        let gout = inner.insert_node(Default::default(), Node::GroupOutput(0));
        inner.connect(
            OutPinId { node: gin, output: 0 },
            InPinId { node: gout, input: 0 },
        );
        Self {
            name: "Group".to_owned(),
            inner,
            inputs: vec!["in0".to_owned()],
            outputs: vec!["out0".to_owned()],
        }
    }

    /// Header title.
    pub fn title(&self) -> String {
        self.name.clone()
    }

    pub fn num_inputs(&self) -> usize {
        self.inputs.len()
    }

    pub fn num_outputs(&self) -> usize {
        self.outputs.len()
    }

    /// Name of external input pin `i` (falls back to a generic label).
    pub fn input_name(&self, i: usize) -> &str {
        self.inputs.get(i).map(String::as_str).unwrap_or("in")
    }

    /// Name of external output pin `j` (falls back to a generic label).
    pub fn output_name(&self, j: usize) -> &str {
        self.outputs.get(j).map(String::as_str).unwrap_or("out")
    }

    /// Append a new external input and a matching `GroupInput` marker inside.
    pub fn add_input(&mut self) {
        let idx = self.inputs.len();
        self.inputs.push(format!("in{idx}"));
        self.inner
            .insert_node(Default::default(), Node::GroupInput(idx));
    }

    /// Append a new external output and a matching `GroupOutput` marker inside.
    pub fn add_output(&mut self) {
        let idx = self.outputs.len();
        self.outputs.push(format!("out{idx}"));
        self.inner
            .insert_node(Default::default(), Node::GroupOutput(idx));
    }
}
