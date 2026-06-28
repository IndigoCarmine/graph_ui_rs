//! Evaluate a graph containing a Python `Custom` node.
//!
//! Builds: Constant(3) and Constant(4) feeding a Custom node that computes the
//! Euclidean norm `result = (a**2 + b**2) ** 0.5`, then pulls the output via the
//! engine's evaluator and prints it. For a=3, b=4 the expected result is 5.
//!
//! Run (from the track-d worktree, shared target dir):
//!   CARGO_TARGET_DIR=/home/claude/repos/graph_ui_rs/target \
//!     cargo run -p graph_engine --example python_custom

use egui_snarl::{InPinId, OutPinId, Snarl};
use graph_engine::{evaluate, CustomNode, Node};

fn main() {
    let mut snarl = Snarl::<Node>::new();

    let a = snarl.insert_node(Default::default(), Node::Constant(3.0));
    let b = snarl.insert_node(Default::default(), Node::Constant(4.0));

    let custom = Node::Custom(CustomNode {
        name: "hypot".to_owned(),
        code: "result = (a**2 + b**2) ** 0.5".to_owned(),
        inputs: vec!["a".to_owned(), "b".to_owned()],
        outputs: vec!["result".to_owned()],
        last_error: None,
    });
    let node = snarl.insert_node(Default::default(), custom);

    snarl.connect(
        OutPinId { node: a, output: 0 },
        InPinId { node, input: 0 },
    );
    snarl.connect(
        OutPinId { node: b, output: 0 },
        InPinId { node, input: 1 },
    );

    let out = evaluate(&snarl, OutPinId { node, output: 0 });
    println!("hypot(3, 4) = {}", out.pretty());
    assert_eq!(out, graph_engine::Value::Scalar(5.0));
    println!("OK");
}
