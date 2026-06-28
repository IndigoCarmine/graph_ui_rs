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

    // --- renaming -----------------------------------------------------------

    /// Rename the group (header + breadcrumb label).
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }

    /// Rename external input pin `i`. No-op if `i` is out of range.
    pub fn set_input_name(&mut self, i: usize, name: impl Into<String>) {
        if let Some(slot) = self.inputs.get_mut(i) {
            *slot = name.into();
        }
    }

    /// Rename external output pin `j`. No-op if `j` is out of range.
    pub fn set_output_name(&mut self, j: usize, name: impl Into<String>) {
        if let Some(slot) = self.outputs.get_mut(j) {
            *slot = name.into();
        }
    }

    // --- removal (keeps the marker nodes in `inner` consistent) -------------

    /// Remove external input `i`: drop its name and delete the matching
    /// `Node::GroupInput(i)` marker from `inner`, then re-index every higher
    /// marker down by one so the `GroupInput` indices stay contiguous and keep
    /// matching `inputs` (e.g. after removing input 1, `GroupInput(2)` becomes
    /// `GroupInput(1)`). No-op if `i` is out of range.
    ///
    /// Removing the marker node via [`Snarl::remove_node`] also drops any wires
    /// attached to it, so no dangling connections are left behind.
    pub fn remove_input(&mut self, i: usize) {
        if i >= self.inputs.len() {
            return;
        }
        self.inputs.remove(i);

        // Delete the marker for the removed index, if present.
        if let Some(id) = self
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupInput(k) if *k == i).then_some(id))
        {
            self.inner.remove_node(id);
        }

        // Shift every higher marker down by one to close the gap.
        let to_shift: Vec<(egui_snarl::NodeId, usize)> = self
            .inner
            .node_ids()
            .filter_map(|(id, n)| match n {
                Node::GroupInput(k) if *k > i => Some((id, *k)),
                _ => None,
            })
            .collect();
        for (id, k) in to_shift {
            if let Some(Node::GroupInput(slot)) = self.inner.get_node_mut(id) {
                *slot = k - 1;
            }
        }
    }

    /// Remove external output `j`: drop its name and delete the matching
    /// `Node::GroupOutput(j)` marker from `inner`, then re-index every higher
    /// marker down by one so the `GroupOutput` indices stay contiguous and keep
    /// matching `outputs`. No-op if `j` is out of range.
    ///
    /// As with [`Self::remove_input`], deleting the marker node also drops its
    /// wires, so nothing dangles.
    pub fn remove_output(&mut self, j: usize) {
        if j >= self.outputs.len() {
            return;
        }
        self.outputs.remove(j);

        if let Some(id) = self
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupOutput(k) if *k == j).then_some(id))
        {
            self.inner.remove_node(id);
        }

        let to_shift: Vec<(egui_snarl::NodeId, usize)> = self
            .inner
            .node_ids()
            .filter_map(|(id, n)| match n {
                Node::GroupOutput(k) if *k > j => Some((id, *k)),
                _ => None,
            })
            .collect();
        for (id, k) in to_shift {
            if let Some(Node::GroupOutput(slot)) = self.inner.get_node_mut(id) {
                *slot = k - 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Value;
    use egui_snarl::{InPinId, OutPinId};

    /// Count `GroupInput` markers in `inner` whose index == `i`.
    fn count_input_markers(g: &GroupNode, i: usize) -> usize {
        g.inner
            .node_ids()
            .filter(|(_, n)| matches!(n, Node::GroupInput(k) if *k == i))
            .count()
    }

    /// Count `GroupOutput` markers in `inner` whose index == `j`.
    fn count_output_markers(g: &GroupNode, j: usize) -> usize {
        g.inner
            .node_ids()
            .filter(|(_, n)| matches!(n, Node::GroupOutput(k) if *k == j))
            .count()
    }

    #[test]
    fn new_default_has_one_passthrough_io() {
        let g = GroupNode::new_default();
        assert_eq!(g.num_inputs(), 1);
        assert_eq!(g.num_outputs(), 1);
        assert_eq!(count_input_markers(&g, 0), 1);
        assert_eq!(count_output_markers(&g, 0), 1);
    }

    #[test]
    fn add_input_output_grows_names_and_markers() {
        let mut g = GroupNode::new_default();
        g.add_input();
        g.add_output();
        assert_eq!(g.num_inputs(), 2);
        assert_eq!(g.num_outputs(), 2);
        // Each new external pin gets exactly one matching marker.
        assert_eq!(count_input_markers(&g, 1), 1);
        assert_eq!(count_output_markers(&g, 1), 1);
    }

    #[test]
    fn remove_input_reindexes_higher_markers() {
        let mut g = GroupNode::new_default();
        g.add_input(); // in1
        g.add_input(); // in2  -> inputs = [in0, in1, in2]
        assert_eq!(g.num_inputs(), 3);

        // Remove the middle input. inputs becomes [in0, in2], and the marker
        // that was GroupInput(2) must have been re-indexed to GroupInput(1).
        g.remove_input(1);
        assert_eq!(g.num_inputs(), 2);
        // No marker left for the old top index 2.
        assert_eq!(count_input_markers(&g, 2), 0);
        // Index 1 now exists again (re-indexed from the old 2).
        assert_eq!(count_input_markers(&g, 1), 1);
        assert_eq!(count_input_markers(&g, 0), 1);
    }

    #[test]
    fn remove_output_reindexes_higher_markers() {
        let mut g = GroupNode::new_default();
        g.add_output(); // out1
        g.add_output(); // out2 -> outputs = [out0, out1, out2]
        assert_eq!(g.num_outputs(), 3);

        g.remove_output(0);
        assert_eq!(g.num_outputs(), 2);
        assert_eq!(count_output_markers(&g, 2), 0);
        assert_eq!(count_output_markers(&g, 1), 1);
        assert_eq!(count_output_markers(&g, 0), 1);
    }

    #[test]
    fn remove_out_of_range_is_noop() {
        let mut g = GroupNode::new_default();
        g.remove_input(5);
        g.remove_output(5);
        assert_eq!(g.num_inputs(), 1);
        assert_eq!(g.num_outputs(), 1);
    }

    #[test]
    fn rename_helpers() {
        let mut g = GroupNode::new_default();
        g.set_name("Adder");
        g.set_input_name(0, "a");
        g.set_output_name(0, "sum");
        assert_eq!(g.title(), "Adder");
        assert_eq!(g.input_name(0), "a");
        assert_eq!(g.output_name(0), "sum");
    }

    #[test]
    fn two_inputs_summed_evaluates() {
        use crate::evaluate;

        // Build a group: GroupOutput(0) = GroupInput(0) + GroupInput(1).
        let mut g = GroupNode::new_default();
        g.add_input(); // now 2 inputs (in0, in1)

        let gin0 = g
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupInput(0)).then_some(id))
            .unwrap();
        let gin1 = g
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupInput(1)).then_some(id))
            .unwrap();
        let gout = g
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupOutput(0)).then_some(id))
            .unwrap();

        // Drop the default passthrough wire and route through an Add.
        g.inner.drop_inputs(InPinId { node: gout, input: 0 });
        let add = g.inner.insert_node(Default::default(), Node::Add);
        g.inner
            .connect(OutPinId { node: gin0, output: 0 }, InPinId { node: add, input: 0 });
        g.inner
            .connect(OutPinId { node: gin1, output: 0 }, InPinId { node: add, input: 1 });
        g.inner
            .connect(OutPinId { node: add, output: 0 }, InPinId { node: gout, input: 0 });

        // Outer: Constant(4) and Constant(6) feed the group; expect 10.
        let mut snarl = Snarl::<Node>::new();
        let a = snarl.insert_node(Default::default(), Node::Constant(4.0));
        let b = snarl.insert_node(Default::default(), Node::Constant(6.0));
        let grp = snarl.insert_node(Default::default(), Node::Group(g));
        snarl.connect(OutPinId { node: a, output: 0 }, InPinId { node: grp, input: 0 });
        snarl.connect(OutPinId { node: b, output: 0 }, InPinId { node: grp, input: 1 });

        let out = evaluate(&snarl, OutPinId { node: grp, output: 0 });
        assert_eq!(out, Value::Scalar(10.0));
    }
}
