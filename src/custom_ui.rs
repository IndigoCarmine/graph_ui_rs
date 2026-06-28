//! Body UI for Python custom nodes (Track D).
//!
//! Rendered inside the custom node in the editor: a code editor for the Python
//! snippet (plus, once implemented, I/O name editing and a "Run" button that
//! executes `CustomNode::run` and surfaces the result or error).
//!
//! STUB (Track D): add input/output name editors and a Run/Test button that
//! calls `c.run(&inputs)` and writes any error into `c.last_error`.

use egui_snarl::{NodeId, Snarl};
use graph_engine::Node;

/// Render the body of a Python custom node.
pub fn body(node: NodeId, snarl: &mut Snarl<Node>, ui: &mut egui::Ui) {
    if let Some(Node::Custom(c)) = snarl.get_node_mut(node) {
        ui.add(
            egui::TextEdit::multiline(&mut c.code)
                .code_editor()
                .desired_rows(4)
                .desired_width(220.0),
        );
        if let Some(err) = &c.last_error {
            ui.colored_label(egui::Color32::RED, err);
        }
    }
}
