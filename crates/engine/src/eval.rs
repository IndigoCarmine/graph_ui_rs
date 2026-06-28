//! Pull-based graph evaluation.
//!
//! Evaluation is lazy and demand-driven: to display the value at a node you
//! call [`evaluate_input`] (or [`evaluate`] for a specific output pin) and the
//! evaluator walks *backwards* along the wires, computing only what is needed.
//! It caches per-output results within a single evaluation and guards against
//! cycles so a feedback loop in the graph cannot hang the UI.

use std::collections::{HashMap, HashSet};

use egui_snarl::{InPinId, NodeId, OutPinId, Snarl};

use crate::node::Node;
use crate::value::Value;

/// Evaluate the value produced at a specific output `pin`.
///
/// Walks the graph backwards from `pin`, pulling each upstream input. Caches
/// intermediate results and detects cycles (a node currently being evaluated
/// that is reached again yields a safe default instead of recursing forever).
pub fn evaluate(snarl: &Snarl<Node>, pin: OutPinId) -> Value {
    // Recursion stack for cycle detection + a per-evaluation memo cache.
    // `OutPinId` derives `Hash`/`Eq`, so both can be keyed on it directly.
    let mut visiting: HashSet<OutPinId> = HashSet::new();
    let mut cache: HashMap<OutPinId, Value> = HashMap::new();
    evaluate_pin(snarl, pin, &mut visiting, &mut cache)
}

/// Internal worker for [`evaluate`] that threads the cycle-guard recursion
/// stack (`visiting`) and a memo `cache` through the backward walk.
fn evaluate_pin(
    snarl: &Snarl<Node>,
    pin: OutPinId,
    visiting: &mut HashSet<OutPinId>,
    cache: &mut HashMap<OutPinId, Value>,
) -> Value {
    if let Some(cached) = cache.get(&pin) {
        return cached.clone();
    }

    // CYCLE GUARD: if this output pin is already on the recursion stack we have
    // looped back to it through the wiring; break the loop with a safe default
    // rather than recursing forever.
    if !visiting.insert(pin) {
        return Value::Scalar(0.0);
    }

    let node = match snarl.get_node(pin.node) {
        Some(node) => node,
        // Dangling pin (node removed): treat as a safe default.
        None => {
            visiting.remove(&pin);
            return Value::Scalar(0.0);
        }
    };

    let value = match node {
        Node::Constant(c) => Value::Scalar(*c),
        Node::Add => {
            let a = input_value(snarl, pin.node, 0, visiting, cache)
                .as_scalar()
                .unwrap_or(0.0);
            let b = input_value(snarl, pin.node, 1, visiting, cache)
                .as_scalar()
                .unwrap_or(0.0);
            Value::Scalar(a + b)
        }
        Node::Multiply => {
            let a = input_value(snarl, pin.node, 0, visiting, cache)
                .as_scalar()
                .unwrap_or(1.0);
            let b = input_value(snarl, pin.node, 1, visiting, cache)
                .as_scalar()
                .unwrap_or(1.0);
            Value::Scalar(a * b)
        }
        Node::Sin => {
            let a = input_value(snarl, pin.node, 0, visiting, cache)
                .as_scalar()
                .unwrap_or(0.0);
            Value::Scalar(a.sin())
        }
        Node::MakeVec3 => {
            let x = input_value(snarl, pin.node, 0, visiting, cache)
                .as_scalar()
                .unwrap_or(0.0);
            let y = input_value(snarl, pin.node, 1, visiting, cache)
                .as_scalar()
                .unwrap_or(0.0);
            let z = input_value(snarl, pin.node, 2, visiting, cache)
                .as_scalar()
                .unwrap_or(0.0);
            Value::Vec3([x, y, z])
        }
        Node::Array { count, offset } => {
            let count = *count;
            let offset = *offset;
            let base = input_value(snarl, pin.node, 0, visiting, cache);
            let mut items = Vec::with_capacity(count);
            for i in 0..count {
                let step = i as f64;
                if let Some(p) = base.as_vec3() {
                    items.push(Value::Vec3([
                        p[0] + step * offset[0],
                        p[1] + step * offset[1],
                        p[2] + step * offset[2],
                    ]));
                } else {
                    // FALLBACK: the base value has no positional interpretation
                    // (e.g. a `List`), so the offset can't be applied — clone
                    // the base for each replica instead.
                    items.push(base.clone());
                }
            }
            Value::List(items)
        }
        // The sink defensively forwards whatever feeds its single input. It has
        // no real output pin, but evaluating it should still be well-defined.
        Node::Output => input_value(snarl, pin.node, 0, visiting, cache),
    };

    visiting.remove(&pin);
    cache.insert(pin, value.clone());
    value
}

/// Resolve the value feeding input `idx` of `node` during a walk: follow the
/// first connected wire (if any) back to its source output, otherwise fall back
/// to the node's [`Node::default_input`].
fn input_value(
    snarl: &Snarl<Node>,
    node: NodeId,
    idx: usize,
    visiting: &mut HashSet<OutPinId>,
    cache: &mut HashMap<OutPinId, Value>,
) -> Value {
    let in_pin = snarl.in_pin(InPinId { node, input: idx });
    if let Some(&source) = in_pin.remotes.first() {
        evaluate_pin(snarl, source, visiting, cache)
    } else {
        match snarl.get_node(node) {
            Some(n) => n.default_input(idx),
            None => Value::Scalar(0.0),
        }
    }
}

/// Convenience wrapper used by the GUI preview: evaluate whatever feeds input
/// `idx` of `node`. If the input pin has no wire, the node's
/// [`Node::default_input`] is returned.
pub fn evaluate_input(snarl: &Snarl<Node>, node: NodeId, idx: usize) -> Value {
    let in_pin = snarl.in_pin(InPinId { node, input: idx });
    if let Some(&source) = in_pin.remotes.first() {
        evaluate(snarl, source)
    } else {
        match snarl.get_node(node) {
            Some(n) => n.default_input(idx),
            None => Value::Scalar(0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_snarl::Snarl;

    // `Snarl::insert_node` wants an `egui::Pos2`, but `egui` is only a
    // transitive dependency of this crate (it isn't named in Cargo.toml), so we
    // can't write `egui::pos2(..)` here. `Pos2: Default` (= the origin) and the
    // target type is inferred from `insert_node`'s signature, so a type-inferred
    // `Default::default()` yields a position without naming the `egui` crate.

    #[test]
    fn add_of_two_constants() {
        let mut snarl = Snarl::<Node>::new();
        let a = snarl.insert_node(Default::default(), Node::Constant(2.0));
        let b = snarl.insert_node(Default::default(), Node::Constant(3.0));
        let add = snarl.insert_node(Default::default(), Node::Add);

        snarl.connect(
            OutPinId { node: a, output: 0 },
            InPinId { node: add, input: 0 },
        );
        snarl.connect(
            OutPinId { node: b, output: 0 },
            InPinId { node: add, input: 1 },
        );

        let out = evaluate(&snarl, OutPinId { node: add, output: 0 });
        assert_eq!(out, Value::Scalar(5.0));
    }

    #[test]
    fn array_translates_a_point() {
        let mut snarl = Snarl::<Node>::new();
        // A MakeVec3 fed by nothing defaults to (0, 0, 0).
        let v = snarl.insert_node(Default::default(), Node::MakeVec3);
        let arr = snarl.insert_node(
            Default::default(),
            Node::Array {
                count: 3,
                offset: [1.0, 0.0, 0.0],
            },
        );
        snarl.connect(
            OutPinId { node: v, output: 0 },
            InPinId { node: arr, input: 0 },
        );

        let out = evaluate(&snarl, OutPinId { node: arr, output: 0 });
        assert_eq!(
            out,
            Value::List(vec![
                Value::Vec3([0.0, 0.0, 0.0]),
                Value::Vec3([1.0, 0.0, 0.0]),
                Value::Vec3([2.0, 0.0, 0.0]),
            ])
        );
    }

    #[test]
    fn array_of_constant_point_treats_scalar_as_point() {
        // A Constant broadcasts to a point via as_vec3, so the offset applies.
        let mut snarl = Snarl::<Node>::new();
        let c = snarl.insert_node(Default::default(), Node::Constant(0.0));
        let arr = snarl.insert_node(
            Default::default(),
            Node::Array {
                count: 3,
                offset: [1.0, 0.0, 0.0],
            },
        );
        snarl.connect(
            OutPinId { node: c, output: 0 },
            InPinId { node: arr, input: 0 },
        );

        let out = evaluate(&snarl, OutPinId { node: arr, output: 0 });
        assert_eq!(
            out,
            Value::List(vec![
                Value::Vec3([0.0, 0.0, 0.0]),
                Value::Vec3([1.0, 0.0, 0.0]),
                Value::Vec3([2.0, 0.0, 0.0]),
            ])
        );
    }

    #[test]
    fn cycle_does_not_hang() {
        // Wire an Add node's output back into one of its own inputs (via a
        // second Add) to form a feedback loop; evaluation must terminate.
        let mut snarl = Snarl::<Node>::new();
        let add1 = snarl.insert_node(Default::default(), Node::Add);
        let add2 = snarl.insert_node(Default::default(), Node::Add);

        // add1.in0 <- add2.out ; add2.in0 <- add1.out  (a cycle)
        snarl.connect(
            OutPinId { node: add2, output: 0 },
            InPinId { node: add1, input: 0 },
        );
        snarl.connect(
            OutPinId { node: add1, output: 0 },
            InPinId { node: add2, input: 0 },
        );

        let out = evaluate(&snarl, OutPinId { node: add1, output: 0 });
        // Must be a finite scalar (cycle guard returns 0.0 at the loop point).
        match out {
            Value::Scalar(s) => assert!(s.is_finite()),
            other => panic!("expected a finite scalar, got {other:?}"),
        }
    }

    #[test]
    fn evaluate_input_uses_default_when_unwired() {
        let snarl_with_default = {
            let mut snarl = Snarl::<Node>::new();
            let mul = snarl.insert_node(Default::default(), Node::Multiply);
            (snarl, mul)
        };
        let (snarl, mul) = snarl_with_default;
        // Multiply's unwired default is the multiplicative identity 1.0.
        assert_eq!(evaluate_input(&snarl, mul, 0), Value::Scalar(1.0));
    }
}
