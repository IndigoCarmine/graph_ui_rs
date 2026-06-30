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
use graph_engine::{CustomNode, GroupNode, Node, Value};

/// Pin / wire colour encoding the value type that flows through it.
fn pin_color(value: &Value) -> Color32 {
    match value {
        Value::Scalar(_) => Color32::from_rgb(0x6c, 0xc6, 0x4b), // green
        Value::Vec3(_) => Color32::from_rgb(0x4b, 0x8b, 0xc6),   // blue
        Value::List(_) => Color32::from_rgb(0xd9, 0x8a, 0x3a),   // orange
        Value::Molecule(_) => Color32::from_rgb(0x00, 0xcd, 0x9c), // teal (geometry)
    }
}

/// A representative value for a node's (single) output, used purely to pick a
/// pin colour without forcing a full graph evaluation every frame.
fn output_kind_value(node: &Node) -> Value {
    match node {
        Node::MakeVec3 => Value::Vec3([0.0; 3]),
        Node::Array { .. } => Value::List(Vec::new()),
        // Scalars + dynamically-typed kinds (Group/Custom/markers) colour as scalar.
        _ => Value::Scalar(0.0),
    }
}

/// All node variants offered in the "Add" menus, with a freshly-defaulted
/// instance to insert.
fn palette() -> Vec<(&'static str, Node)> {
    vec![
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
        ("Group (function)", Node::Group(GroupNode::new_default())),
        ("Python", Node::Custom(CustomNode::new_default())),
    ]
}

/// The `egui-snarl` viewer: turns `graph_engine::Node`s into pins / widgets and
/// handles wiring + context menus.
#[derive(Default)]
pub struct NodeViewer {
    /// Set by a group node's body UI to request "diving into" that group; the
    /// `App` consumes it after drawing and pushes it onto the navigation stack.
    enter_request: Option<NodeId>,
}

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
        // Group/Custom inputs are named pins; built-ins show their unconnected
        // default value inline.
        let (label, color) = match snarl.get_node(node_id) {
            Some(Node::Group(g)) => (Some(g.input_name(idx).to_owned()), pin_color(&Value::Scalar(0.0))),
            Some(Node::Custom(c)) => (Some(c.input_name(idx).to_owned()), pin_color(&Value::Scalar(0.0))),
            Some(n) => {
                let default = n.default_input(idx);
                let label = pin.remotes.is_empty().then(|| default.pretty());
                (label, pin_color(&default))
            }
            None => (None, Color32::GRAY),
        };
        if let Some(label) = label {
            ui.label(label);
        }
        PinInfo::circle().with_fill(color)
    }

    fn show_output(
        &mut self,
        pin: &OutPin,
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Node>,
    ) -> impl egui_snarl::ui::SnarlPin + 'static {
        let node_id = pin.id.node;
        let out_idx = pin.id.output;
        // Decide the label without holding a borrow across the mutable Constant edit.
        let label: Option<String> = match snarl.get_node(node_id) {
            Some(Node::Group(g)) => Some(g.output_name(out_idx).to_owned()),
            Some(Node::Custom(c)) => Some(c.output_name(out_idx).to_owned()),
            Some(Node::Constant(_)) => None, // editable DragValue below
            Some(n) => Some(n.title()),
            None => None,
        };
        match label {
            None => {
                if let Some(Node::Constant(value)) = snarl.get_node_mut(node_id) {
                    ui.add(egui::DragValue::new(value).speed(0.1));
                }
            }
            Some(label) => {
                ui.label(label);
            }
        }
        let color = match snarl.get_node(node_id) {
            Some(n) => pin_color(&output_kind_value(n)),
            None => Color32::GRAY,
        };
        PinInfo::circle().with_fill(color)
    }

    fn has_body(&mut self, node: &Node) -> bool {
        matches!(
            node,
            Node::Array { .. } | Node::Group(_) | Node::Custom(_)
        )
    }

    fn show_body(
        &mut self,
        node: NodeId,
        _inputs: &[InPin],
        _outputs: &[OutPin],
        ui: &mut egui::Ui,
        snarl: &mut Snarl<Node>,
    ) {
        // Determine the kind first so we don't hold a borrow across the hooks.
        enum Kind {
            Array,
            Group,
            Custom,
            Other,
        }
        let kind = match snarl.get_node(node) {
            Some(Node::Array { .. }) => Kind::Array,
            Some(Node::Group(_)) => Kind::Group,
            Some(Node::Custom(_)) => Kind::Custom,
            _ => Kind::Other,
        };
        match kind {
            Kind::Array => {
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
            // Per-kind body UIs live in their own modules (Track C / Track D).
            Kind::Group => crate::group_ui::body(node, snarl, ui, &mut self.enter_request),
            Kind::Custom => crate::custom_ui::body(node, snarl, ui),
            Kind::Other => {}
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
    /// Navigation path of group node ids the user has "dived into"; empty means
    /// editing the root graph. Resolved each frame by [`descend`].
    nav: Vec<NodeId>,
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

        // Branch 3: Constant -> Group (function; passthrough by default, dive in
        // via "✎ Edit contents" to build its inner graph) -> Output.
        let c3 = snarl.insert_node(egui::pos2(40.0, 520.0), Node::Constant(7.0));
        let grp = snarl.insert_node(
            egui::pos2(300.0, 520.0),
            Node::Group(GroupNode::new_default()),
        );
        let out3 = snarl.insert_node(egui::pos2(560.0, 520.0), Node::Output);
        snarl.connect(out(c3, 0), inp(grp, 0));
        snarl.connect(out(grp, 0), inp(out3, 0));

        // Branch 4: (10, 5) -> Python custom node (result = a + b) -> Output.
        let pa = snarl.insert_node(egui::pos2(40.0, 660.0), Node::Constant(10.0));
        let pb = snarl.insert_node(egui::pos2(40.0, 760.0), Node::Constant(5.0));
        let py = snarl.insert_node(
            egui::pos2(300.0, 700.0),
            Node::Custom(CustomNode::new_default()),
        );
        let out4 = snarl.insert_node(egui::pos2(560.0, 700.0), Node::Output);
        snarl.connect(out(pa, 0), inp(py, 0));
        snarl.connect(out(pb, 0), inp(py, 1));
        snarl.connect(out(py, 0), inp(out4, 0));

        Self {
            snarl,
            viewer: NodeViewer::default(),
            style: SnarlStyle::new(),
            spawn_offset: 0.0,
            nav: Vec::new(),
        }
    }

    /// Insert a node from the toolbar into the currently-navigated graph.
    fn spawn(&mut self, node: Node) {
        let p = egui::pos2(120.0 + self.spawn_offset, 80.0 + self.spawn_offset);
        let nav = self.nav.clone();
        descend(&mut self.snarl, &nav).insert_node(p, node);
        self.spawn_offset = (self.spawn_offset + 28.0) % 280.0;
    }

    /// Breadcrumb labels for the navigation path ("Root" then each group name).
    fn breadcrumb_labels(&self) -> Vec<String> {
        let mut labels = vec!["Root".to_owned()];
        let mut cur = &self.snarl;
        for id in &self.nav {
            match cur.get_node(*id) {
                Some(Node::Group(g)) => {
                    labels.push(g.name.clone());
                    cur = &g.inner;
                }
                _ => break,
            }
        }
        labels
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

        // Breadcrumb: shows the group nesting; click a crumb to pop back up.
        let labels = self.breadcrumb_labels();
        let mut nav_to: Option<usize> = None;
        egui::Panel::top("breadcrumb").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                for (k, label) in labels.iter().enumerate() {
                    if k > 0 {
                        ui.label("›");
                    }
                    let is_current = k + 1 == labels.len();
                    if ui.selectable_label(is_current, label).clicked() {
                        nav_to = Some(k);
                    }
                }
                if labels.len() > 1 {
                    ui.separator();
                    ui.weak("editing inside a group");
                }
            });
        });
        if let Some(k) = nav_to {
            self.nav.truncate(k);
        }

        // Preview always evaluates the ROOT graph's Output nodes.
        egui::Panel::bottom("preview")
            .resizable(true)
            .default_size(200.0)
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.show_preview(ui);
                });
            });

        // Central area: the currently-navigated (possibly nested) graph.
        let nav = self.nav.clone();
        let snarl = descend(&mut self.snarl, &nav);
        SnarlWidget::new()
            .id_salt("graph-ui-snarl")
            .style(self.style)
            .show(snarl, &mut self.viewer, ui);

        // A group body UI may have requested diving into a group this frame.
        if let Some(id) = self.viewer.enter_request.take() {
            self.nav.push(id);
        }
    }
}

/// Walk `path` (a chain of group node ids) from `root` down to the innermost
/// group's inner graph. A stale id (missing node or not a group) stops the walk
/// and returns the deepest graph reached so far.
fn descend<'a>(root: &'a mut Snarl<Node>, path: &[NodeId]) -> &'a mut Snarl<Node> {
    let Some((first, rest)) = path.split_first() else {
        return root;
    };
    // Validate with a short immutable borrow so the early-return below does not
    // hold a borrow across `return root` (which the borrow checker rejects).
    if !matches!(root.get_node(*first), Some(Node::Group(_))) {
        return root;
    }
    match root.get_node_mut(*first) {
        Some(Node::Group(g)) => descend(&mut g.inner, rest),
        _ => unreachable!("verified to be a Group above"),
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
