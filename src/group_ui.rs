//! Body UI for Function/Group nodes (Track C).
//!
//! Rendered inside the group node in the editor. The "Edit contents" button
//! requests diving into the group (breadcrumb navigation handled by `App`).
//!
//! STUB (Track C): expand into an I/O editor — rename the group, add/remove
//! inputs & outputs via `GroupNode::add_input()` / `add_output()` (and keep the
//! inner `GroupInput`/`GroupOutput` markers consistent), maybe a node count.

use egui_snarl::{NodeId, Snarl};
use graph_engine::Node;

/// Render the body of a group node. Set `*enter = Some(node)` to ask `App` to
/// navigate into this group's inner graph.
pub fn body(node: NodeId, snarl: &mut Snarl<Node>, ui: &mut egui::Ui, enter: &mut Option<NodeId>) {
    if let Some(Node::Group(g)) = snarl.get_node_mut(node) {
        ui.label(format!("{} in · {} out", g.num_inputs(), g.num_outputs()));
        if ui.button("✎ Edit contents").clicked() {
            *enter = Some(node);
        }
    }
}
