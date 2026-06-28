//! Comprehensive example: build ONE graph that exercises every node kind in the
//! engine, then evaluate and print each result.
//!
//! Covers: Constant, Add, Multiply, Sin, MakeVec3, Array, Output, Group
//! (a function with its own inner graph + I/O), and Custom (embedded Python).
//!
//! Run:  cargo run -p graph_engine --example all_nodes
//!
//! (`egui` is only a transitive dependency of this crate, so node positions use
//! `Default::default()` — `Pos2: Default` is the origin — rather than naming
//! `egui::pos2`.)

use egui_snarl::{InPinId, OutPinId, Snarl};
use graph_engine::{evaluate, CustomNode, GroupNode, Node, Value};

fn out(node: egui_snarl::NodeId, output: usize) -> OutPinId {
    OutPinId { node, output }
}
fn inp(node: egui_snarl::NodeId, input: usize) -> InPinId {
    InPinId { node, input }
}

fn main() {
    let mut snarl = Snarl::<Node>::new();
    let p = <_>::default; // node position (origin)

    // --- scalar math: (3 + 4) = 7, then sin(7), then 7 * 2 = 14 ---
    let c3 = snarl.insert_node(p(), Node::Constant(3.0));
    let c4 = snarl.insert_node(p(), Node::Constant(4.0));
    let add = snarl.insert_node(p(), Node::Add);
    snarl.connect(out(c3, 0), inp(add, 0));
    snarl.connect(out(c4, 0), inp(add, 1));

    let sin = snarl.insert_node(p(), Node::Sin);
    snarl.connect(out(add, 0), inp(sin, 0));

    let c2 = snarl.insert_node(p(), Node::Constant(2.0));
    let mul = snarl.insert_node(p(), Node::Multiply);
    snarl.connect(out(add, 0), inp(mul, 0));
    snarl.connect(out(c2, 0), inp(mul, 1));

    // --- vector + array: MakeVec3(3,4,0) replicated 4x with +x offset ---
    let mv = snarl.insert_node(p(), Node::MakeVec3);
    snarl.connect(out(c3, 0), inp(mv, 0)); // x = 3
    snarl.connect(out(c4, 0), inp(mv, 1)); // y = 4
    let arr = snarl.insert_node(
        p(),
        Node::Array { count: 4, offset: [1.0, 0.0, 0.0] },
    );
    snarl.connect(out(mv, 0), inp(arr, 0));

    // --- Output sink (the GUI's "show the result" node) on the Add result ---
    let output = snarl.insert_node(p(), Node::Output);
    snarl.connect(out(add, 0), inp(output, 0));

    // --- Group (function): out0 = in0 * 2, built from its own inner graph ---
    let group = {
        let mut g = GroupNode::new_default(); // 1-in / 1-out passthrough
        g.set_name("Doubler");
        g.set_input_name(0, "x");
        g.set_output_name(0, "2x");
        // Find the boundary markers and replace the passthrough with `x * 2`.
        let gin = find_marker(&g, true);
        let gout = find_marker(&g, false);
        g.inner.drop_inputs(inp(gout, 0)); // remove the straight-through wire
        let two = g.inner.insert_node(p(), Node::Constant(2.0));
        let gmul = g.inner.insert_node(p(), Node::Multiply);
        g.inner.connect(out(gin, 0), inp(gmul, 0));
        g.inner.connect(out(two, 0), inp(gmul, 1));
        g.inner.connect(out(gmul, 0), inp(gout, 0));
        snarl.insert_node(p(), Node::Group(g))
    };
    snarl.connect(out(add, 0), inp(group, 0)); // 7 -> Doubler -> 14

    // --- Custom (Python): result = (a*a + b) ---
    let py = {
        let c = CustomNode {
            name: "Py".to_owned(),
            code: "result = a * a + b".to_owned(),
            inputs: vec!["a".to_owned(), "b".to_owned()],
            outputs: vec!["result".to_owned()],
            last_error: None,
        };
        snarl.insert_node(p(), Node::Custom(c))
    };
    snarl.connect(out(c3, 0), inp(py, 0)); // a = 3
    snarl.connect(out(c4, 0), inp(py, 1)); // b = 4

    // --- evaluate & report ---
    println!("Add        3 + 4            = {}", evaluate(&snarl, out(add, 0)).pretty());
    println!("Sin        sin(7)           = {}", evaluate(&snarl, out(sin, 0)).pretty());
    println!("Multiply   7 * 2            = {}", evaluate(&snarl, out(mul, 0)).pretty());
    println!("MakeVec3   (3, 4, 0)        = {}", evaluate(&snarl, out(mv, 0)).pretty());
    println!("Array      x4, +x offset    = {}", evaluate(&snarl, out(arr, 0)).pretty());
    println!("Output     (forwards Add)   = {}", graph_engine::evaluate_input(&snarl, output, 0).pretty());
    println!("Group      Doubler(7)       = {}", evaluate(&snarl, out(group, 0)).pretty());
    println!("Custom     py: 3*3 + 4      = {}", evaluate(&snarl, out(py, 0)).pretty());

    // sanity checks
    assert_eq!(evaluate(&snarl, out(add, 0)), Value::Scalar(7.0));
    assert_eq!(evaluate(&snarl, out(mul, 0)), Value::Scalar(14.0));
    assert_eq!(evaluate(&snarl, out(group, 0)), Value::Scalar(14.0));
    assert_eq!(evaluate(&snarl, out(py, 0)), Value::Scalar(13.0));
    if let Value::List(items) = evaluate(&snarl, out(arr, 0)) {
        assert_eq!(items.len(), 4);
    } else {
        panic!("Array should produce a List");
    }
    println!("\nOK — every node kind evaluated.");
}

/// Find the (only) `GroupInput(0)` or `GroupOutput(0)` marker in a group.
fn find_marker(g: &GroupNode, input: bool) -> egui_snarl::NodeId {
    g.inner
        .node_ids()
        .find_map(|(id, n)| {
            let hit = if input {
                matches!(n, Node::GroupInput(0))
            } else {
                matches!(n, Node::GroupOutput(0))
            };
            hit.then_some(id)
        })
        .expect("new_default seeds one input and one output marker")
}
