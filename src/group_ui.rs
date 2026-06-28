//! Body UI for Function/Group nodes (Track C).
//!
//! Rendered inside the group node in the editor. It is a compact I/O editor:
//! rename the group, edit / add / remove the external input & output names
//! (which keep the inner `GroupInput`/`GroupOutput` marker nodes consistent via
//! [`GroupNode`]'s data-model helpers), and an "Edit contents" button that asks
//! `App` to dive into the group's inner graph (breadcrumb navigation).

use egui_snarl::{NodeId, Snarl};
use graph_engine::Node;

/// Render the body of a group node. Set `*enter = Some(node)` to ask `App` to
/// navigate into this group's inner graph.
pub fn body(node: NodeId, snarl: &mut Snarl<Node>, ui: &mut egui::Ui, enter: &mut Option<NodeId>) {
    let Some(Node::Group(g)) = snarl.get_node_mut(node) else {
        return;
    };

    // Editable group name.
    ui.horizontal(|ui| {
        ui.label("name");
        ui.add(egui::TextEdit::singleline(&mut g.name).desired_width(120.0));
    });

    ui.separator();

    // --- inputs ---
    ui.label("inputs");
    let mut remove_input: Option<usize> = None;
    for i in 0..g.num_inputs() {
        ui.horizontal(|ui| {
            if ui.small_button("－").clicked() {
                remove_input = Some(i);
            }
            // Edit the name in place via the data model's slot.
            let mut name = g.input_name(i).to_owned();
            if ui
                .add(egui::TextEdit::singleline(&mut name).desired_width(100.0))
                .changed()
            {
                g.set_input_name(i, name);
            }
        });
    }
    if ui.button("＋ input").clicked() {
        g.add_input();
    }
    if let Some(i) = remove_input {
        g.remove_input(i);
    }

    ui.separator();

    // --- outputs ---
    ui.label("outputs");
    let mut remove_output: Option<usize> = None;
    for j in 0..g.num_outputs() {
        ui.horizontal(|ui| {
            if ui.small_button("－").clicked() {
                remove_output = Some(j);
            }
            let mut name = g.output_name(j).to_owned();
            if ui
                .add(egui::TextEdit::singleline(&mut name).desired_width(100.0))
                .changed()
            {
                g.set_output_name(j, name);
            }
        });
    }
    if ui.button("＋ output").clicked() {
        g.add_output();
    }
    if let Some(j) = remove_output {
        g.remove_output(j);
    }

    ui.separator();

    if ui.button("✎ Edit contents").clicked() {
        *enter = Some(node);
    }
}
