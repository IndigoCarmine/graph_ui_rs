//! GUI (Track B): a Blender-style node-graph editor on the egui-wgpu stack.
//!
//! Wires `graph_engine` (Track A) into an `egui-snarl` node editor with a
//! live evaluation preview at the bottom. The engine API is consumed only
//! through its public signatures; this file implements no evaluation logic.

use eframe::CreationContext;
use egui::Color32;
use egui_snarl::{
    ui::{PinInfo, SnarlStyle, SnarlViewer, SnarlWidget},
    InPin, InPinId, NodeId, OutPin, OutPinId, Snarl,
};
use graph_engine::{Node, Value};

/// Pin / wire colour encoding the value type that flows through it.
fn pin_color(value: &Value) -> Color32 {
    match value {
        Value::Scalar(_) => Color32::from_rgb(0x6c, 0xc6, 0x4b), // green
        Value::Vec3(_) => Color32::from_rgb(0x4b, 0x8b, 0xc6),   // blue
        Value::List(_) => Color32::from_rgb(0xd9, 0x8a, 0x3a),   // orange
    }
}

/// A representative value for a node's (single) output, used purely to pick a
/// pin colour without forcing a full graph evaluation every frame.
fn output_kind_value(node: &Node) -> Value {
    match node {
        Node::Constant(_) | Node::Add | Node::Multiply | Node::Sin | Node::Output => {
            Value::Scalar(0.0)
        }
        Node::MakeVec3 => Value::Vec3([0.0; 3]),
        Node::Array { .. } => Value::List(Vec::new()),
    }
}

/// All node variants offered in the "Add" menus, with a freshly-defaulted
/// instance to insert.
fn palette() -> [(&'static str, Node); 7] {
    [
        ("Constant", Node::Constant(1.0)),
        ("Add", Node::Add),
        ("Multiply", Node::Multiply),
        ("Sin", Node::Sin),
        ("MakeVec3", Node::MakeVec3),
        (
            "Array",
            Node::Array {
                count: 5,
                offset: [1.0, 0.0, 0.0],
            },
        ),
        ("Output", Node::Output),
    ]
}

/// The `egui-snarl` viewer: turns `graph_engine::Node`s into pins / widgets and
/// handles wiring + context menus.
pub struct NodeViewer;

impl SnarlViewer<Node> for NodeViewer {
    fn title(&mut self, node: &Node) -> String {
        node.title().to_owned()
    }

    fn inputs(&mut self, node: &Node) -> usize {
        node.inputs()
    }

    fn outputs(&mut self, node: &Node) -> usize {
        node.outputs()
    }

    fn show_input(
        &mut self,
        pin: &InPin,
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Node>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        let node_id = pin.id.node;
        let idx = pin.id.input;
        // The default the engine would fall back to on an unconnected pin: used
        // for the colour and (when unconnected) a small inline preview label.
        let default = snarl[node_id].default_input(idx);
        if pin.remotes.is_empty() {
            ui.label(default.pretty());
        }
        PinInfo::circle().with_fill(pin_color(&default))
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Node>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        let node_id = pin.id.node;
        // Constant exposes its editable scalar right on the output side.
        if let Some(Node::Constant(value)) = snarl.get_node_mut(node_id) {
            ui.add(egui::DragValue::new(value).speed(0.1));
        } else {
            let title = snarl[node_id].title();
            ui.label(title);
        }
        let color = pin_color(&output_kind_value(&snarl[node_id]));
        PinInfo::circle().with_fill(color)
    }

    fn has_body(&mut self, node: &Node) -> bool {
        matches!(node, Node::Array { .. })
    }

    fn show_body(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Node>,
    ) {
        if let Some(Node::Array { count, offset }) = snarl.get_node_mut(node) {
            ui.horizontal(|ui| {
                ui.label("count");
                ui.add(egui::DragValue::new(count).range(0..=1024));
            });
            ui.horizontal(|ui| {
                ui.label("offset");
                for c in offset.iter_mut() {
                    ui.add(egui::DragValue::new(c).speed(0.1));
                }
            });
        }
    }

    fn connect(&mut self, from: &OutPin, to: &InPin, snarl: &mut Snarl<Node>) {
        // Each input takes a single wire: clear whatever was there first.
        snarl.drop_inputs(to.id);
        snarl.connect(from.id, to.id);
    }

    fn has_graph_menu(&mut self, _pos: egui::Pos2, _snarl: &mut Snarl<Node>) -> bool {
        true
    }

    fn show_graph_menu(&mut self, pos: egui::Pos2, ui: &mut egui::Ui, snarl: &mut Snarl<Node>) {
        ui.label("Add node");
        for (name, node) in palette() {
            if ui.button(name).clicked() {
                snarl.insert_node(pos, node);
                ui.close();
            }
        }
    }

    fn has_node_menu(&mut self, _node: &Node) -> bool {
        true
    }

    fn show_node_menu(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Node>,
    ) {
        ui.label("Node");
        if ui.button("Remove").clicked() {
            snarl.remove_node(node);
            ui.close();
        }
    }
}

/// The eframe application: owns the graph, the viewer and the editor style.
pub struct App {
    snarl: Snarl<Node>,
    viewer: NodeViewer,
    style: SnarlStyle,
    /// Running offset so toolbar-spawned nodes don't stack on one spot.
    spawn_offset: f32,
}

impl App {
    pub fn new(_cc: &CreationContext<'_>) -> Self {
        let mut snarl = Snarl::new();

        // Branch 1: (2) + (3) -> Output
        let c1 = snarl.insert_node(egui::pos2(40.0, 60.0), Node::Constant(2.0));
        let c2 = snarl.insert_node(egui::pos2(40.0, 190.0), Node::Constant(3.0));
        let add = snarl.insert_node(egui::pos2(280.0, 110.0), Node::Add);
        let out1 = snarl.insert_node(egui::pos2(520.0, 120.0), Node::Output);
        snarl.connect(out(c1, 0), inp(add, 0));
        snarl.connect(out(c2, 0), inp(add, 1));
        snarl.connect(out(add, 0), inp(out1, 0));

        // Branch 2: MakeVec3 -> Array -> Output (the "Array modifier" showcase)
        let mv = snarl.insert_node(egui::pos2(40.0, 360.0), Node::MakeVec3);
        let arr = snarl.insert_node(
            egui::pos2(300.0, 380.0),
            Node::Array {
                count: 5,
                offset: [1.0, 0.0, 0.0],
            },
        );
        let out2 = snarl.insert_node(egui::pos2(540.0, 380.0), Node::Output);
        snarl.connect(out(mv, 0), inp(arr, 0));
        snarl.connect(out(arr, 0), inp(out2, 0));

        Self {
            snarl,
            viewer: NodeViewer,
            style: SnarlStyle::new(),
            spawn_offset: 0.0,
        }
    }

    /// Insert a node from the toolbar at a spread-out position near the origin.
    fn spawn(&mut self, node: Node) {
        let p = egui::pos2(120.0 + self.spawn_offset, 80.0 + self.spawn_offset);
        self.snarl.insert_node(p, node);
        self.spawn_offset = (self.spawn_offset + 28.0) % 280.0;
    }

    /// Bottom preview: evaluate every `Output` node and render its result,
    /// scatter-plotting list-of-vec3 outputs like a Blender Array.
    fn show_preview(&mut self, ui: &mut egui::Ui) {
        ui.heading("Preview");
        let outputs: Vec<NodeId> = self
            .snarl
            .node_ids()
            .filter_map(|(id, node)| matches!(node, Node::Output).then_some(id))
            .collect();

        if outputs.is_empty() {
            ui.label("(no Output nodes — add one to see results)");
            return;
        }

        for (i, id) in outputs.into_iter().enumerate() {
            let value = graph_engine::evaluate_input(&self.snarl, id, 0);
            ui.label(format!("Output #{i}: {}", value.pretty()));
            if let Value::List(items) = &value {
                let points: Vec<[f64; 3]> = items.iter().filter_map(Value::as_vec3).collect();
                if !points.is_empty() {
                    self.scatter(ui, &points);
                }
            }
        }
    }

    /// Draw a simple auto-fit 2D scatter of the (x, y) of each point.
    fn scatter(&self, ui: &mut egui::Ui, points: &[[f64; 3]]) {
        let desired = egui::vec2(ui.available_width().min(420.0), 140.0);
        let (rect, _response) = ui.allocate_exact_size(desired, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_gray(24));

        // Compute bounds (guard against a degenerate single-point span).
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in points {
            min_x = min_x.min(p[0]);
            max_x = max_x.max(p[0]);
            min_y = min_y.min(p[1]);
            max_y = max_y.max(p[1]);
        }
        let span_x = (max_x - min_x).max(1e-6);
        let span_y = (max_y - min_y).max(1e-6);
        let pad = 14.0_f32;
        let inner = rect.shrink(pad);

        for p in points {
            let fx = ((p[0] - min_x) / span_x) as f32;
            let fy = ((p[1] - min_y) / span_y) as f32;
            let pos = egui::pos2(
                inner.left() + fx * inner.width(),
                // Flip Y so +y points up, like a normal plot.
                inner.bottom() - fy * inner.height(),
            );
            painter.circle_filled(pos, 4.0, pin_color(&Value::Vec3(*p)));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("toolbar").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("graph_ui_rs");
                ui.separator();
                ui.menu_button("Add", |ui| {
                    for (name, node) in palette() {
                        if ui.button(name).clicked() {
                            self.spawn(node);
                            ui.close();
                        }
                    }
                });
                ui.separator();
                ui.label("right-click the canvas for the node menu");
            });
        });

        egui::Panel::bottom("preview")
            .resizable(true)
            .default_size(200.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.show_preview(ui);
                });
            });

        // Remaining central area: the node editor itself.
        SnarlWidget::new()
            .id_salt("graph-ui-snarl")
            .style(self.style)
            .show(&mut self.snarl, &mut self.viewer, ui);
    }
}

/// Helper: build an output-pin id.
fn out(node: NodeId, output: usize) -> OutPinId {
    OutPinId { node, output }
}

/// Helper: build an input-pin id.
fn inp(node: NodeId, input: usize) -> InPinId {
    InPinId { node, input }
}
