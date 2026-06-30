//! Pull-based graph evaluation.
//!
//! Evaluation is lazy and demand-driven: to display the value at a node you
//! call [`evaluate_input`] (or [`evaluate`] for a specific output pin) and the
//! evaluator walks *backwards* along the wires, computing only what is needed.
//! It caches per-output results within a single evaluation and guards against
//! cycles so a feedback loop in the graph cannot hang the UI.
//!
//! Extensible kinds:
//! - `Group` nodes recurse into their inner graph. The group's external inputs
//!   are evaluated in the outer graph and injected via [`EvalCtx::group_inputs`]
//!   so that `GroupInput(i)` markers inside the group resolve to them; the
//!   group's output `j` is the value feeding the inner `GroupOutput(j)` marker.
//! - `Custom` nodes delegate to [`crate::custom::CustomNode::run`] (Python).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use egui_snarl::{InPinId, NodeId, OutPinId, Snarl};

use build_md_rs::gromacs::pre_coordinator::pre_coordinate;
use build_md_rs::gromacs::{make_oligorosette, make_rosette};
use build_md_rs::{Coordinate, FastStruct, Rotation, Substructure, XyzAtom, XyzMolecule};

use crate::node::Node;
use crate::value::{MolAtom, MolData, Value};

// ---- molecule <-> build_md_rs conversions ---------------------------------

/// Flatten an `XyzMolecule` into the graph's transport `MolData`.
fn xyz_to_moldata(x: &XyzMolecule) -> MolData {
    let atoms = x
        .children
        .iter()
        .map(|a| MolAtom {
            symbol: a.base.symbol.clone(),
            pos: [a.base.coordinate.x, a.base.coordinate.y, a.base.coordinate.z],
        })
        .collect();
    MolData {
        atoms,
        bonds: Vec::new(),
    }
}

/// Flatten a whole `Substructure` (every molecule's atoms, in order).
fn sub_to_moldata(s: &Substructure<XyzMolecule>) -> MolData {
    let mut atoms = Vec::new();
    for m in s.iter() {
        for a in &m.children {
            atoms.push(MolAtom {
                symbol: a.base.symbol.clone(),
                pos: [a.base.coordinate.x, a.base.coordinate.y, a.base.coordinate.z],
            });
        }
    }
    MolData {
        atoms,
        bonds: Vec::new(),
    }
}

/// Rebuild an `XyzMolecule` from transport `MolData` so the builders can run.
fn moldata_to_xyz(m: &MolData) -> XyzMolecule {
    let children = m
        .atoms
        .iter()
        .enumerate()
        .map(|(i, a)| {
            XyzAtom::new(
                a.symbol.clone(),
                i as i64,
                Coordinate::new(a.pos[0], a.pos[1], a.pos[2]),
            )
        })
        .collect();
    XyzMolecule::new("mol", 0, children)
}

/// Compose an intrinsic XYZ-Euler rotation (degrees) into a single [`Rotation`].
fn euler_rotation(deg: [f64; 3]) -> Rotation {
    Rotation::from_euler_x(deg[0].to_radians())
        .then(&Rotation::from_euler_y(deg[1].to_radians()))
        .then(&Rotation::from_euler_z(deg[2].to_radians()))
}

/// Per-evaluation context. Carries the values injected for `GroupInput(i)`
/// markers while evaluating inside a group (empty at the top level).
#[derive(Clone, Copy, Default)]
struct EvalCtx<'a> {
    group_inputs: &'a [Value],
}

/// Evaluate the value produced at a specific output `pin`.
///
/// Walks the graph backwards from `pin`, pulling each upstream input. Caches
/// intermediate results and detects cycles (a node currently being evaluated
/// that is reached again yields a safe default instead of recursing forever).
pub fn evaluate(snarl: &Snarl<Node>, pin: OutPinId) -> Value {
    let mut visiting: HashSet<OutPinId> = HashSet::new();
    let mut cache: HashMap<OutPinId, Value> = HashMap::new();
    evaluate_pin(snarl, pin, EvalCtx::default(), &mut visiting, &mut cache)
}

/// Internal worker threading the cycle-guard recursion stack (`visiting`), a
/// memo `cache`, and the group-input `ctx` through the backward walk.
fn evaluate_pin(
    snarl: &Snarl<Node>,
    pin: OutPinId,
    ctx: EvalCtx<'_>,
    visiting: &mut HashSet<OutPinId>,
    cache: &mut HashMap<OutPinId, Value>,
) -> Value {
    if let Some(cached) = cache.get(&pin) {
        return cached.clone();
    }

    // CYCLE GUARD: looping back to a pin already on the recursion stack breaks
    // the loop with a safe default rather than recursing forever.
    if !visiting.insert(pin) {
        return Value::Scalar(0.0);
    }

    let value = match snarl.get_node(pin.node) {
        None => Value::Scalar(0.0), // dangling pin (node removed)
        Some(node) => match node {
            Node::Constant(c) => Value::Scalar(*c),
            Node::Add => {
                let a = input_scalar(snarl, pin.node, 0, 0.0, ctx, visiting, cache);
                let b = input_scalar(snarl, pin.node, 1, 0.0, ctx, visiting, cache);
                Value::Scalar(a + b)
            }
            Node::Multiply => {
                let a = input_scalar(snarl, pin.node, 0, 1.0, ctx, visiting, cache);
                let b = input_scalar(snarl, pin.node, 1, 1.0, ctx, visiting, cache);
                Value::Scalar(a * b)
            }
            Node::Sin => {
                let a = input_scalar(snarl, pin.node, 0, 0.0, ctx, visiting, cache);
                Value::Scalar(a.sin())
            }
            Node::MakeVec3 => {
                let x = input_scalar(snarl, pin.node, 0, 0.0, ctx, visiting, cache);
                let y = input_scalar(snarl, pin.node, 1, 0.0, ctx, visiting, cache);
                let z = input_scalar(snarl, pin.node, 2, 0.0, ctx, visiting, cache);
                Value::Vec3([x, y, z])
            }
            Node::Array { count, offset } => {
                let (count, offset) = (*count, *offset);
                let base = input_value(snarl, pin.node, 0, ctx, visiting, cache);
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
                        // No positional interpretation (e.g. a List): clone.
                        items.push(base.clone());
                    }
                }
                Value::List(items)
            }
            // Sinks defensively forward their single input.
            Node::Output | Node::GroupOutput(_) => {
                input_value(snarl, pin.node, 0, ctx, visiting, cache)
            }
            // A group's i-th injected external input.
            Node::GroupInput(i) => ctx.group_inputs.get(*i).cloned().unwrap_or(Value::Scalar(0.0)),
            // Recurse into the group's inner graph.
            Node::Group(g) => {
                eval_group_output(snarl, pin.node, g, pin.output, ctx, visiting, cache)
            }
            // --- supramolecular assembly nodes ---
            Node::LoadMonomer { path } => {
                let p = Path::new(path);
                let loaded = if path.to_ascii_lowercase().ends_with(".mol2") {
                    XyzMolecule::from_mol2_file(p).ok()
                } else {
                    XyzMolecule::from_xyz_file(p).ok()
                };
                match loaded {
                    Some(x) => Value::Molecule(xyz_to_moldata(&x)),
                    None => Value::Molecule(MolData::default()),
                }
            }
            Node::PreCoordinate { top, side, other } => {
                let m = input_molecule(snarl, pin.node, 0, ctx, visiting, cache);
                let mut x = moldata_to_xyz(&m);
                let max_idx = (*top).max(*side).max(*other);
                if x.children.len() > max_idx {
                    pre_coordinate(&mut x, *top, *side, *other);
                }
                Value::Molecule(xyz_to_moldata(&x))
            }
            Node::Rosette { n, size, angle, degree } => {
                let m = input_molecule(snarl, pin.node, 0, ctx, visiting, cache);
                if m.is_empty() {
                    Value::Molecule(MolData::default())
                } else {
                    let x = moldata_to_xyz(&m);
                    let sub = make_rosette(&x, *n, *size, *angle, *degree);
                    Value::Molecule(sub_to_moldata(&sub))
                }
            }
            Node::OligoRosette { n, length, angle, slip, degree } => {
                let m = input_molecule(snarl, pin.node, 0, ctx, visiting, cache);
                if m.is_empty() {
                    Value::Molecule(MolData::default())
                } else {
                    // Treat the whole incoming geometry as one rosette layer.
                    let ros = Substructure::new(vec![moldata_to_xyz(&m)]);
                    let sub = make_oligorosette(&ros, *n, *length, *angle, *slip, *degree);
                    Value::Molecule(sub_to_moldata(&sub))
                }
            }
            Node::MolArray { n, offset, euler_deg } => {
                let m = input_molecule(snarl, pin.node, 0, ctx, visiting, cache);
                if m.is_empty() || *n == 0 {
                    Value::Molecule(MolData::default())
                } else {
                    let x = moldata_to_xyz(&m);
                    let mut fs = FastStruct::<XyzMolecule>::from_molecule(&x);
                    fs.replicate(*n);
                    fs.linear_translate(&Coordinate::new(offset[0], offset[1], offset[2]));
                    fs.linear_rotate(&euler_rotation(*euler_deg));
                    Value::Molecule(xyz_to_moldata(&fs.generate_as_molecule()))
                }
            }
            Node::MoleculeOutput => input_value(snarl, pin.node, 0, ctx, visiting, cache),

            // Run the embedded Python and cache every output pin at once.
            Node::Custom(c) => {
                let inputs: Vec<Value> = (0..c.num_inputs())
                    .map(|i| input_value(snarl, pin.node, i, ctx, visiting, cache))
                    .collect();
                let outs = c
                    .run(&inputs)
                    .unwrap_or_else(|_| vec![Value::Scalar(0.0); c.num_outputs()]);
                for (k, v) in outs.iter().enumerate() {
                    cache.insert(OutPinId { node: pin.node, output: k }, v.clone());
                }
                outs.get(pin.output).cloned().unwrap_or(Value::Scalar(0.0))
            }
        },
    };

    visiting.remove(&pin);
    cache.insert(pin, value.clone());
    value
}

/// Evaluate group output `out_idx`: compute the group's external inputs in the
/// outer graph, then evaluate the inner `GroupOutput(out_idx)` marker's source
/// with those inputs injected (a fresh inner cycle-guard / cache).
fn eval_group_output(
    outer: &Snarl<Node>,
    group_node: NodeId,
    group: &crate::group::GroupNode,
    out_idx: usize,
    outer_ctx: EvalCtx<'_>,
    outer_visiting: &mut HashSet<OutPinId>,
    outer_cache: &mut HashMap<OutPinId, Value>,
) -> Value {
    // External inputs, evaluated in the OUTER graph.
    let ext: Vec<Value> = (0..group.num_inputs())
        .map(|i| input_value(outer, group_node, i, outer_ctx, outer_visiting, outer_cache))
        .collect();

    // Find the GroupOutput(out_idx) marker inside the group.
    let target = group.inner.node_ids().find_map(|(id, node)| {
        matches!(node, Node::GroupOutput(j) if *j == out_idx).then_some(id)
    });

    match target {
        Some(go_id) => {
            let inner_ctx = EvalCtx { group_inputs: &ext };
            let mut inner_visiting: HashSet<OutPinId> = HashSet::new();
            let mut inner_cache: HashMap<OutPinId, Value> = HashMap::new();
            input_value(
                &group.inner,
                go_id,
                0,
                inner_ctx,
                &mut inner_visiting,
                &mut inner_cache,
            )
        }
        None => Value::Scalar(0.0),
    }
}

/// Resolve the value feeding input `idx` of `node`: follow the first connected
/// wire back to its source output, otherwise fall back to `default_input`.
fn input_value(
    snarl: &Snarl<Node>,
    node: NodeId,
    idx: usize,
    ctx: EvalCtx<'_>,
    visiting: &mut HashSet<OutPinId>,
    cache: &mut HashMap<OutPinId, Value>,
) -> Value {
    let in_pin = snarl.in_pin(InPinId { node, input: idx });
    if let Some(&source) = in_pin.remotes.first() {
        evaluate_pin(snarl, source, ctx, visiting, cache)
    } else {
        match snarl.get_node(node) {
            Some(n) => n.default_input(idx),
            None => Value::Scalar(0.0),
        }
    }
}

/// Like [`input_value`] but coerced to a scalar with a per-op fallback.
fn input_scalar(
    snarl: &Snarl<Node>,
    node: NodeId,
    idx: usize,
    fallback: f64,
    ctx: EvalCtx<'_>,
    visiting: &mut HashSet<OutPinId>,
    cache: &mut HashMap<OutPinId, Value>,
) -> f64 {
    input_value(snarl, node, idx, ctx, visiting, cache)
        .as_scalar()
        .unwrap_or(fallback)
}

/// Like [`input_value`] but coerced to a molecular geometry; non-`Molecule`
/// inputs (or an unwired pin) resolve to an empty `MolData`.
fn input_molecule(
    snarl: &Snarl<Node>,
    node: NodeId,
    idx: usize,
    ctx: EvalCtx<'_>,
    visiting: &mut HashSet<OutPinId>,
    cache: &mut HashMap<OutPinId, Value>,
) -> MolData {
    match input_value(snarl, node, idx, ctx, visiting, cache) {
        Value::Molecule(m) => m,
        _ => MolData::default(),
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
        // Wire two Add nodes' outputs into each other to form a feedback loop;
        // evaluation must terminate.
        let mut snarl = Snarl::<Node>::new();
        let add1 = snarl.insert_node(Default::default(), Node::Add);
        let add2 = snarl.insert_node(Default::default(), Node::Add);

        snarl.connect(
            OutPinId { node: add2, output: 0 },
            InPinId { node: add1, input: 0 },
        );
        snarl.connect(
            OutPinId { node: add1, output: 0 },
            InPinId { node: add2, input: 0 },
        );

        let out = evaluate(&snarl, OutPinId { node: add1, output: 0 });
        match out {
            Value::Scalar(s) => assert!(s.is_finite()),
            other => panic!("expected a finite scalar, got {other:?}"),
        }
    }

    #[test]
    fn evaluate_input_uses_default_when_unwired() {
        let mut snarl = Snarl::<Node>::new();
        let mul = snarl.insert_node(Default::default(), Node::Multiply);
        // Multiply's unwired default is the multiplicative identity 1.0.
        assert_eq!(evaluate_input(&snarl, mul, 0), Value::Scalar(1.0));
    }

    #[test]
    fn group_passes_input_through_to_output() {
        use crate::group::GroupNode;

        // Build a group whose inner graph adds 10 to its single input:
        //   GroupInput(0) --\
        //                    Add --> GroupOutput(0)
        //   Constant(10) ---/
        let mut g = GroupNode::new_default(); // 1 in, 1 out, passthrough
        // Replace the passthrough with: input + 10.
        let gin = g
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupInput(0)).then_some(id))
            .unwrap();
        let gout = g
            .inner
            .node_ids()
            .find_map(|(id, n)| matches!(n, Node::GroupOutput(0)).then_some(id))
            .unwrap();
        g.inner.drop_inputs(InPinId { node: gout, input: 0 });
        let ten = g.inner.insert_node(Default::default(), Node::Constant(10.0));
        let add = g.inner.insert_node(Default::default(), Node::Add);
        g.inner
            .connect(OutPinId { node: gin, output: 0 }, InPinId { node: add, input: 0 });
        g.inner
            .connect(OutPinId { node: ten, output: 0 }, InPinId { node: add, input: 1 });
        g.inner
            .connect(OutPinId { node: add, output: 0 }, InPinId { node: gout, input: 0 });

        // Outer graph: Constant(5) -> Group -> read output 0. Expect 15.
        let mut snarl = Snarl::<Node>::new();
        let five = snarl.insert_node(Default::default(), Node::Constant(5.0));
        let grp = snarl.insert_node(Default::default(), Node::Group(g));
        snarl.connect(
            OutPinId { node: five, output: 0 },
            InPinId { node: grp, input: 0 },
        );

        let out = evaluate(&snarl, OutPinId { node: grp, output: 0 });
        assert_eq!(out, Value::Scalar(15.0));
    }

    #[test]
    fn rosette_pipeline_scales_with_n() {
        use std::io::Write;

        // A tiny two-atom monomer on disk for LoadMonomer to read.
        let path = std::env::temp_dir().join("sp_builder_test_monomer.xyz");
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "2\nmonomer\nC 0.0 0.0 0.0\nO 1.2 0.0 0.0").unwrap();
        drop(f);

        let atoms_for = |n: usize| -> usize {
            let mut snarl = Snarl::<Node>::new();
            let load = snarl.insert_node(
                Default::default(),
                Node::LoadMonomer {
                    path: path.to_string_lossy().into_owned(),
                },
            );
            let ros = snarl.insert_node(
                Default::default(),
                Node::Rosette { n, size: 2.0, angle: 30.0, degree: true },
            );
            let out = snarl.insert_node(Default::default(), Node::MoleculeOutput);
            snarl.connect(OutPinId { node: load, output: 0 }, InPinId { node: ros, input: 0 });
            snarl.connect(OutPinId { node: ros, output: 0 }, InPinId { node: out, input: 0 });
            match evaluate_input(&snarl, out, 0) {
                Value::Molecule(m) => m.atoms.len(),
                other => panic!("expected Molecule, got {other:?}"),
            }
        };

        assert_eq!(atoms_for(3), 6); // 3 copies × 2 atoms
        assert_eq!(atoms_for(6), 12); // scales with n
    }
}
