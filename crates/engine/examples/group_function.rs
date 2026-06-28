//! Example: a Function/Group node computing `y = a * scale + b`.
//!
//! Builds a group whose inner graph wires
//!     GroupInput(0) ("a") --\
//!                            Multiply --\
//!     Constant(scale) ------/            Add --> GroupOutput(0) ("y")
//!     GroupInput(1) ("b") ---------------/
//! then drops that group into an outer graph fed by two constants and evaluates
//! the group's output with the pull-based engine.
//!
//! Run with:
//!   CARGO_TARGET_DIR=/home/claude/repos/graph_ui_rs/target \
//!     cargo run -p graph_engine --example group_function

use egui_snarl::{InPinId, OutPinId, Snarl};
use graph_engine::{evaluate, GroupNode, Node, Value};

fn main() {
    let scale = 3.0;
    let a = 5.0;
    let b = 2.0;

    // --- build the group: y = a * scale + b ---
    let mut g = GroupNode::new_default(); // starts with 1 in / 1 out passthrough
    g.set_name("a*scale + b");
    g.add_input(); // now two inputs: "a" (0) and "b" (1)
    g.set_input_name(0, "a");
    g.set_input_name(1, "b");
    g.set_output_name(0, "y");

    // Locate the boundary markers.
    let gin_a = find(&g.inner, |n| matches!(n, Node::GroupInput(0)));
    let gin_b = find(&g.inner, |n| matches!(n, Node::GroupInput(1)));
    let gout = find(&g.inner, |n| matches!(n, Node::GroupOutput(0)));

    // Replace the default passthrough wire with the real computation.
    g.inner.drop_inputs(InPinId { node: gout, input: 0 });
    let scale_c = g.inner.insert_node(Default::default(), Node::Constant(scale));
    let mul = g.inner.insert_node(Default::default(), Node::Multiply);
    let add = g.inner.insert_node(Default::default(), Node::Add);

    // a * scale
    g.inner
        .connect(OutPinId { node: gin_a, output: 0 }, InPinId { node: mul, input: 0 });
    g.inner
        .connect(OutPinId { node: scale_c, output: 0 }, InPinId { node: mul, input: 1 });
    // (a * scale) + b
    g.inner
        .connect(OutPinId { node: mul, output: 0 }, InPinId { node: add, input: 0 });
    g.inner
        .connect(OutPinId { node: gin_b, output: 0 }, InPinId { node: add, input: 1 });
    // -> group output
    g.inner
        .connect(OutPinId { node: add, output: 0 }, InPinId { node: gout, input: 0 });

    // --- outer graph: Constant(a), Constant(b) -> Group ---
    let mut snarl = Snarl::<Node>::new();
    let ca = snarl.insert_node(Default::default(), Node::Constant(a));
    let cb = snarl.insert_node(Default::default(), Node::Constant(b));
    let grp = snarl.insert_node(Default::default(), Node::Group(g));
    snarl.connect(OutPinId { node: ca, output: 0 }, InPinId { node: grp, input: 0 });
    snarl.connect(OutPinId { node: cb, output: 0 }, InPinId { node: grp, input: 1 });

    // --- evaluate ---
    let y = evaluate(&snarl, OutPinId { node: grp, output: 0 });
    let expected = a * scale + b;

    println!("group 'a*scale + b':  a={a}, scale={scale}, b={b}");
    println!("  y = a*scale + b = {}", y.pretty());
    println!("  (expected {expected})");

    match y {
        Value::Scalar(s) => assert!((s - expected).abs() < 1e-9, "group result mismatch"),
        other => panic!("expected a scalar, got {other:?}"),
    }
    println!("OK");
}

/// Find the first node id matching `pred` in `snarl` (panics if absent).
fn find(snarl: &Snarl<Node>, pred: impl Fn(&Node) -> bool) -> egui_snarl::NodeId {
    snarl
        .node_ids()
        .find_map(|(id, n)| pred(n).then_some(id))
        .expect("node not found")
}
