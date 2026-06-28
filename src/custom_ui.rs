//! Body UI for Python custom nodes (Track D).
//!
//! Rendered inside the custom node in the editor: an editable name, a code
//! editor for the Python snippet, editable lists of input and output variable
//! names (with ＋/－ buttons), and a "▶ Run" button that executes
//! [`graph_engine::CustomNode::run`] with zero-ish default inputs to validate
//! the snippet, writing an Ok summary or the error into `c.last_error`.

use egui_snarl::{NodeId, Snarl};
use graph_engine::{Node, Value};

/// Render the body of a Python custom node.
pub fn body(node: NodeId, snarl: &mut Snarl<Node>, ui: &mut egui::Ui) {
    let Some(Node::Custom(c)) = snarl.get_node_mut(node) else {
        return;
    };

    // Editable display name.
    ui.horizontal(|ui| {
        ui.label("name:");
        ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(150.0));
    });

    // Code editor.
    ui.add(
        egui::TextEdit::multiline(&mut c.code)
            .code_editor()
            .desired_rows(4)
            .desired_width(220.0),
    );

    // Editable input variable names.
    ui.horizontal(|ui| {
        ui.label("inputs");
        if ui.small_button("＋").clicked() {
            let n = c.inputs.len();
            c.inputs.push(format!("in{n}"));
        }
        if ui.small_button("－").clicked() {
            c.inputs.pop();
        }
    });
    for name in c.inputs.iter_mut() {
        ui.add(egui::TextEdit::singleline(name).desired_width(120.0));
    }

    // Editable output variable names.
    ui.horizontal(|ui| {
        ui.label("outputs");
        if ui.small_button("＋").clicked() {
            let n = c.outputs.len();
            c.outputs.push(format!("out{n}"));
        }
        if ui.small_button("－").clicked() {
            c.outputs.pop();
        }
    });
    for name in c.outputs.iter_mut() {
        ui.add(egui::TextEdit::singleline(name).desired_width(120.0));
    }

    // Run/validate the snippet with zero-ish default inputs.
    if ui.button("▶ Run").clicked() {
        let inputs = vec![Value::Scalar(0.0); c.inputs.len()];
        match c.run(&inputs) {
            Ok(outs) => {
                let summary = outs
                    .iter()
                    .zip(c.outputs.iter())
                    .map(|(v, name)| format!("{name} = {}", v.pretty()))
                    .collect::<Vec<_>>()
                    .join(", ");
                c.last_error = Some(if summary.is_empty() {
                    "ok".to_owned()
                } else {
                    format!("ok: {summary}")
                });
            }
            Err(e) => c.last_error = Some(e),
        }
    }

    if let Some(msg) = &c.last_error {
        let color = if msg.starts_with("ok") {
            egui::Color32::from_rgb(0x4c, 0xaf, 0x50)
        } else {
            egui::Color32::RED
        };
        ui.colored_label(color, msg);
    }
}
