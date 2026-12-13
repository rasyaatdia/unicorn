//! Independent bounded oracle for the loan-flow may/must domain.
//! It intentionally uses integer loan keys and repeated whole-graph sweeps,
//! rather than the production LoanId, LoanFlow, transfer, or worklist helpers.
use super::*;
use std::collections::{BTreeSet, VecDeque};

const STATE_FLOW_GENERATOR_VERSION: &str = "p2.3-v1";
const SEMANTIC_GENERATOR_VERSION: &str = "p2.4-v1";

fn differential_manifest() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/differential/MANIFEST.toml"),
    )
    .expect("P2.4 manifest exists")
}

fn assert_manifest_case(
    manifest: &str,
    id: &str,
    expected_decision: &str,
    expected_diagnostics: &[&str],
    observed_decision: &str,
    observed_diagnostics: &[&str],
    status: &str,
) {
    let marker = format!("id = \"{id}\"");
    let position = manifest
        .find(&marker)
        .unwrap_or_else(|| panic!("manifest missing {id}"));
    let start = manifest[..position]
        .rfind("[[case]]")
        .expect("case header exists");
    let end = manifest[position..]
        .find("\n[[case]]")
        .map_or(manifest.len(), |offset| position + offset);
    let record = &manifest[start..end];
    let expected_diagnostics = format!("{expected_diagnostics:?}");
    let observed_diagnostics = format!("{observed_diagnostics:?}");
    for field in [
        format!("expect_decision = \"{expected_decision}\""),
        format!("expect_diagnostics = {expected_diagnostics}"),
        format!("observed_decision = \"{observed_decision}\""),
        format!("observed_diagnostics = {observed_diagnostics}"),
        format!("status = \"{status}\""),
    ] {
        assert!(
            record.lines().any(|line| line == field),
            "{id}: manifest field mismatch: {field}"
        );
    }
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Shared,
    Exclusive,
    End,
    ReadOwner,
    WriteOwner,
    MoveOwner,
    Create(usize),
    EndId(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct OracleState {
    may: BTreeSet<usize>,
    must: BTreeSet<usize>,
}

fn oracle_join(states: &[OracleState]) -> OracleState {
    let Some(first) = states.first() else {
        return OracleState::default();
    };
    let mut result = first.clone();
    for state in &states[1..] {
        result.may.extend(state.may.iter().copied());
        result.must.retain(|key| state.must.contains(key));
    }
    result
}

fn oracle_transfer(events: &[Event], input: &OracleState) -> OracleState {
    let mut output = input.clone();
    for event in events {
        match event {
            Event::Shared | Event::Exclusive => {
                output.may.insert(0);
                output.must.insert(0);
            }
            Event::Create(id) => {
                output.may.insert(*id);
                output.must.insert(*id);
            }
            Event::End => {
                output.may.remove(&0);
                output.must.remove(&0);
            }
            Event::EndId(id) => {
                output.may.remove(id);
                output.must.remove(id);
            }
            Event::ReadOwner | Event::WriteOwner | Event::MoveOwner => {}
        }
    }
    output
}

fn oracle_reachable(edges: &[Vec<usize>]) -> BTreeSet<usize> {
    let mut seen = BTreeSet::new();
    let mut todo = VecDeque::from([0]);
    while let Some(node) = todo.pop_front() {
        if node < edges.len() && seen.insert(node) {
            todo.extend(edges[node].iter().copied());
        }
    }
    seen
}

/// Reference solution by synchronous global sweeps. A finite-height lattice
/// guarantees termination; the generous bound detects accidental regressions.
fn oracle_solve(edges: &[Vec<usize>], events: &[Vec<Event>]) -> Vec<Option<OracleState>> {
    let reachable = oracle_reachable(edges);
    let mut incoming = vec![None; edges.len()];
    let mut outgoing = vec![None; edges.len()];
    incoming[0] = Some(OracleState::default());
    for _round in 0..(edges.len() * 8 + 8) {
        let old_in = incoming.clone();
        let old_out = outgoing.clone();
        for node in 0..edges.len() {
            if !reachable.contains(&node) {
                continue;
            }
            if node != 0 {
                let predecessors: Vec<_> = edges
                    .iter()
                    .enumerate()
                    .filter(|(_, successors)| successors.contains(&node))
                    .filter_map(|(pred, _)| outgoing[pred].clone())
                    .collect();
                if !predecessors.is_empty() {
                    incoming[node] = Some(oracle_join(&predecessors));
                }
            }
            if let Some(input) = &incoming[node] {
                outgoing[node] = Some(oracle_transfer(&events[node], input));
            }
        }
        if old_in == incoming && old_out == outgoing {
            return incoming;
        }
    }
    panic!("oracle did not converge for finite graph");
}

fn production_graph(edges: &[Vec<usize>], events: &[Vec<Event>]) -> ControlFlowGraph {
    let blocks: Vec<BasicBlock> = (0..edges.len())
        .map(|node| BasicBlock {
            id: BasicBlockId(node),
            span: None,
            instructions: events[node]
                .iter()
                .map(|event| Instruction {
                    kind: match event {
                        Event::Shared => InstructionKind::CreateSharedLoan(LoanId(0)),
                        Event::Exclusive => InstructionKind::CreateExclusiveLoan(LoanId(0)),
                        Event::End => InstructionKind::EndLoan {
                            id: LoanId(0),
                            explicit: false,
                        },
                        Event::ReadOwner => InstructionKind::ReadPlace(BindingId(0)),
                        Event::WriteOwner => InstructionKind::WritePlace(BindingId(0)),
                        Event::MoveOwner => InstructionKind::MovePlace(BindingId(0)),
                        Event::Create(id) => InstructionKind::ReborrowPlace(LoanId(*id)),
                        Event::EndId(id) => InstructionKind::EndLoan {
                            id: LoanId(*id),
                            explicit: true,
                        },
                    },
                    span: Span::default(),
                    place: None,
                })
                .collect(),
            terminator: None,
            successors: edges[node].iter().copied().map(BasicBlockId).collect(),
            predecessors: edges
                .iter()
                .enumerate()
                .filter(|(_, succ)| succ.contains(&node))
                .map(|(pred, _)| BasicBlockId(pred))
                .collect(),
            join_kind: None,
        })
        .collect();
    let terminators = edges
        .iter()
        .enumerate()
        .map(|(node, successors)| match successors.as_slice() {
            [] => Terminator::Exit,
            [target] => Terminator::Goto {
                target: BasicBlockId(*target),
                span: None,
            },
            [then_block, else_block] => Terminator::Branch {
                then_block: BasicBlockId(*then_block),
                else_block: BasicBlockId(*else_block),
                span: Span::default(),
            },
            _ => panic!("test graph has unsupported out-degree at {node}"),
        })
        .collect::<Vec<_>>();
    let mut blocks = blocks;
    for (block, terminator) in blocks.iter_mut().zip(terminators) {
        block.terminator = Some(terminator);
    }
    ControlFlowGraph {
        blocks,
        entry: BasicBlockId(0),
        exit: BasicBlockId(edges.len() - 1),
        bindings: vec![Binding {
            id: BindingId(0),
            name: "owner".into(),
            declaration: Span::default(),
            ty: None,
        }],
        parameter_bindings: Vec::new(),
        loans: vec![Loan {
            id: LoanId(0),
            owner: BindingId(0),
            borrower: BindingId(1),
            place: Place {
                binding: BindingId(0),
                projections: Vec::new(),
            },
            kind: BorrowKind::Exclusive,
            origin: Span::default(),
            parent: None,
            state: LoanState::Active,
        }],
        borrower_loans: [(BindingId(1), LoanId(0))].into_iter().collect(),
        holder_loans: HashMap::new(),
    }
}

fn event_sequences(max_len: usize) -> Vec<Vec<Event>> {
    let alphabet = [
        Event::Shared,
        Event::Exclusive,
        Event::End,
        Event::ReadOwner,
        Event::WriteOwner,
        Event::MoveOwner,
    ];
    let mut all = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..max_len {
        let mut next = Vec::new();
        for prefix in &frontier {
            for event in alphabet {
                let mut sequence = prefix.clone();
                sequence.push(event);
                next.push(sequence);
            }
        }
        all.extend(next.iter().cloned());
        frontier = next;
    }
    all
}

fn distribute(sequence: &[Event], nodes: usize) -> Vec<Vec<Event>> {
    let mut events = vec![Vec::new(); nodes];
    for (index, event) in sequence.iter().copied().enumerate() {
        events[index % nodes].push(event);
    }
    events
}

#[test]
fn bounded_cfgs_match_independent_whole_graph_oracle() {
    // Straight line, diamond merge, and loop with an explicit exit.
    let shapes = [
        vec![vec![1], vec![]],
        vec![vec![1, 2], vec![3], vec![3], vec![]],
        vec![vec![1], vec![2, 3], vec![1], vec![]],
    ];
    let sequences = event_sequences(3);
    let mut compared = 0usize;
    let manifest = differential_manifest();
    assert_eq!(STATE_FLOW_GENERATOR_VERSION, "p2.3-v1");
    for (shape_index, edges) in shapes.iter().enumerate() {
        for (sequence_index, sequence) in sequences.iter().enumerate() {
            let case_id = shape_index * sequences.len() + sequence_index + 1;
            assert_manifest_case(
                &manifest,
                &format!("DIFF-CFG-{case_id:03}"),
                "match",
                &[],
                "match",
                &[],
                "VERIFIED",
            );
            let events = distribute(sequence, edges.len());
            let reference = oracle_solve(edges, &events);
            let graph = production_graph(edges, &events);
            let reachable = reachable_blocks(&graph);
            let actual = solve_loan_flow(&graph, &reachable);
            for (node, reference_state) in reference.iter().enumerate() {
                let expected = reference_state.as_ref().map(|state| LoanFlow {
                    maybe_active: state.may.iter().copied().map(LoanId).collect(),
                    definitely_active: state.must.iter().copied().map(LoanId).collect(),
                    definitely_held: BTreeSet::new(),
                });
                assert_eq!(
                    actual.masuk[node], expected,
                    "DIFF-CFG-{case_id:03}; edges={edges:?}, events={events:?}, node={node}"
                );
            }
            verify_loan_flow(&graph, &reachable, &actual).unwrap();
            compared += 1;
        }
    }
    assert_eq!(compared, 777);
}

#[test]
fn independent_multi_loan_may_must_oracle_covers_branch_loop_and_cleanup() {
    let shapes = [
        vec![vec![1], vec![]],
        vec![vec![1, 2], vec![3], vec![3], vec![]],
        vec![vec![1], vec![2, 3], vec![1], vec![]],
    ];
    let alphabet = [
        Event::Create(0),
        Event::Create(1),
        Event::Create(2),
        Event::EndId(0),
        Event::EndId(1),
        Event::EndId(2),
    ];
    let mut sequences = vec![vec![]];
    let mut frontier = vec![vec![]];
    for _ in 0..3 {
        let next = frontier
            .iter()
            .flat_map(|prefix| {
                alphabet.iter().map(move |event| {
                    let mut v = prefix.clone();
                    v.push(*event);
                    v
                })
            })
            .collect::<Vec<_>>();
        sequences.extend(next.iter().cloned());
        frontier = next;
    }
    let mut compared = 0;
    for edges in &shapes {
        for sequence in &sequences {
            let events = distribute(sequence, edges.len());
            let reference = oracle_solve(edges, &events);
            let mut graph = production_graph(edges, &vec![vec![]; edges.len()]);
            graph.bindings.extend([
                Binding {
                    id: BindingId(2),
                    name: "child".into(),
                    declaration: Span::default(),
                    ty: None,
                },
                Binding {
                    id: BindingId(3),
                    name: "owner-b".into(),
                    declaration: Span::default(),
                    ty: None,
                },
                Binding {
                    id: BindingId(4),
                    name: "borrower-b".into(),
                    declaration: Span::default(),
                    ty: None,
                },
            ]);
            graph.loans = vec![
                Loan {
                    id: LoanId(0),
                    owner: BindingId(0),
                    borrower: BindingId(1),
                    place: Place {
                        binding: BindingId(0),
                        projections: vec![],
                    },
                    kind: BorrowKind::Exclusive,
                    origin: Span::default(),
                    parent: None,
                    state: LoanState::Active,
                },
                Loan {
                    id: LoanId(1),
                    owner: BindingId(1),
                    borrower: BindingId(2),
                    place: Place {
                        binding: BindingId(0),
                        projections: vec![],
                    },
                    kind: BorrowKind::Shared,
                    origin: Span::default(),
                    parent: Some(LoanId(0)),
                    state: LoanState::Active,
                },
                Loan {
                    id: LoanId(2),
                    owner: BindingId(3),
                    borrower: BindingId(4),
                    place: Place {
                        binding: BindingId(3),
                        projections: vec![],
                    },
                    kind: BorrowKind::Shared,
                    origin: Span::default(),
                    parent: None,
                    state: LoanState::Active,
                },
            ];
            graph.borrower_loans = [
                (BindingId(1), LoanId(0)),
                (BindingId(2), LoanId(1)),
                (BindingId(4), LoanId(2)),
            ]
            .into_iter()
            .collect();
            for (block, events) in graph.blocks.iter_mut().zip(&events) {
                block.instructions = events
                    .iter()
                    .map(|event| Instruction {
                        kind: match event {
                            Event::Create(id) => InstructionKind::ReborrowPlace(LoanId(*id)),
                            Event::EndId(id) => InstructionKind::EndLoan {
                                id: LoanId(*id),
                                explicit: true,
                            },
                            _ => unreachable!(),
                        },
                        span: Span::default(),
                        place: None,
                    })
                    .collect();
            }
            let reachable = reachable_blocks(&graph);
            let actual = solve_loan_flow(&graph, &reachable);
            for node in 0..edges.len() {
                let normalize = |state: &Option<LoanFlow>| {
                    state.as_ref().map(|state| OracleState {
                        may: state.maybe_active.iter().map(|id| id.0).collect(),
                        must: state.definitely_active.iter().map(|id| id.0).collect(),
                    })
                };
                assert_eq!(
                    normalize(&actual.masuk[node]),
                    reference[node],
                    "multi-loan in edges={edges:?} events={events:?} node={node}"
                );
                let reference_out = reference[node]
                    .as_ref()
                    .map(|state| oracle_transfer(&events[node], state));
                assert_eq!(
                    normalize(&actual.keluar[node]),
                    reference_out,
                    "multi-loan out edges={edges:?} events={events:?} node={node}"
                );
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 777);
}

fn multi_loan_cfg(edges: &[Vec<usize>], events: &[Vec<Event>]) -> ControlFlowGraph {
    let mut cfg = production_graph(edges, &vec![vec![]; edges.len()]);
    cfg.bindings = vec![
        Binding {
            id: BindingId(0),
            name: "owner-a".into(),
            declaration: Span::default(),
            ty: None,
        },
        Binding {
            id: BindingId(1),
            name: "parent-a".into(),
            declaration: Span::default(),
            ty: None,
        },
        Binding {
            id: BindingId(2),
            name: "child-a".into(),
            declaration: Span::default(),
            ty: None,
        },
        Binding {
            id: BindingId(3),
            name: "owner-b".into(),
            declaration: Span::default(),
            ty: None,
        },
        Binding {
            id: BindingId(4),
            name: "borrower-b".into(),
            declaration: Span::default(),
            ty: None,
        },
    ];
    cfg.loans = vec![
        Loan {
            id: LoanId(0),
            owner: BindingId(0),
            borrower: BindingId(1),
            place: Place {
                binding: BindingId(0),
                projections: vec![],
            },
            kind: BorrowKind::Exclusive,
            origin: Span::default(),
            parent: None,
            state: LoanState::Active,
        },
        Loan {
            id: LoanId(1),
            owner: BindingId(1),
            borrower: BindingId(2),
            place: Place {
                binding: BindingId(0),
                projections: vec![],
            },
            kind: BorrowKind::Shared,
            origin: Span::default(),
            parent: Some(LoanId(0)),
            state: LoanState::Active,
        },
        Loan {
            id: LoanId(2),
            owner: BindingId(3),
            borrower: BindingId(4),
            place: Place {
                binding: BindingId(3),
                projections: vec![],
            },
            kind: BorrowKind::Exclusive,
            origin: Span::default(),
            parent: None,
            state: LoanState::Active,
        },
    ];
    cfg.borrower_loans = [
        (BindingId(1), LoanId(0)),
        (BindingId(2), LoanId(1)),
        (BindingId(4), LoanId(2)),
    ]
    .into_iter()
    .collect();
    for (block, block_events) in cfg.blocks.iter_mut().zip(events) {
        block.instructions = block_events
            .iter()
            .map(|event| Instruction {
                kind: match event {
                    Event::Create(id) => InstructionKind::ReborrowPlace(LoanId(*id)),
                    Event::EndId(id) => InstructionKind::EndLoan {
                        id: LoanId(*id),
                        explicit: true,
                    },
                    _ => unreachable!(),
                },
                span: Span::default(),
                place: None,
            })
            .collect();
    }
    cfg
}
fn compare_cleanup_cfg(
    edges: Vec<Vec<usize>>,
    events: Vec<Vec<Event>>,
) -> Vec<Option<OracleState>> {
    let reference = oracle_solve(&edges, &events);
    let cfg = multi_loan_cfg(&edges, &events);
    let reachable = reachable_blocks(&cfg);
    let actual = solve_loan_flow(&cfg, &reachable);
    for node in 0..edges.len() {
        let normalized = |state: &Option<LoanFlow>| {
            state.as_ref().map(|s| OracleState {
                may: s.maybe_active.iter().map(|x| x.0).collect(),
                must: s.definitely_active.iter().map(|x| x.0).collect(),
            })
        };
        assert_eq!(
            normalized(&actual.masuk[node]),
            reference[node],
            "cleanup CFG incoming node={node}, edges={edges:?}, events={events:?}"
        );
        let expected_out = reference[node]
            .as_ref()
            .map(|s| oracle_transfer(&events[node], s));
        assert_eq!(
            normalized(&actual.keluar[node]),
            expected_out,
            "cleanup CFG outgoing node={node}, edges={edges:?}, events={events:?}"
        );
    }
    reference
}
#[test]
fn independent_scope_cleanup_cfg_examples_check_every_merge_state() {
    let active = OracleState {
        may: [0, 1, 2].into_iter().collect(),
        must: [0, 1, 2].into_iter().collect(),
    };
    let after_child = OracleState {
        may: [0, 2].into_iter().collect(),
        must: [0, 2].into_iter().collect(),
    };
    let after_parent = OracleState {
        may: [2].into_iter().collect(),
        must: [2].into_iter().collect(),
    };
    let clean = OracleState::default();
    let line = compare_cleanup_cfg(
        vec![vec![1], vec![2], vec![3], vec![4], vec![5], vec![]],
        vec![
            vec![Event::Create(0), Event::Create(1), Event::Create(2)],
            vec![Event::EndId(1)],
            vec![Event::EndId(0)],
            vec![Event::EndId(2)],
            vec![],
            vec![],
        ],
    );
    assert_eq!(line[1], Some(active.clone()));
    assert_eq!(line[2], Some(after_child.clone()));
    assert_eq!(line[3], Some(after_parent.clone()));
    assert_eq!(line[4], Some(clean.clone()));

    // Normal nested-scope cleanup, both branch scopes, return and break edges all terminate at an exit successor.
    let all_cleanup = vec![Event::EndId(1), Event::EndId(0), Event::EndId(2)];
    let both_branches = compare_cleanup_cfg(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![
            vec![Event::Create(0), Event::Create(1), Event::Create(2)],
            vec![Event::EndId(1), Event::EndId(0), Event::EndId(2)],
            all_cleanup.clone(),
            vec![],
            vec![],
        ],
    );
    assert_eq!(both_branches[3], Some(clean.clone()));
    let one_path_parent_left = compare_cleanup_cfg(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![
            vec![Event::Create(0), Event::Create(1), Event::Create(2)],
            vec![Event::EndId(1), Event::EndId(2)],
            all_cleanup.clone(),
            vec![],
            vec![],
        ],
    );
    assert_eq!(
        one_path_parent_left[3],
        Some(OracleState {
            may: [0].into_iter().collect(),
            must: BTreeSet::new()
        })
    );
    assert_eq!(
        one_path_parent_left[4],
        Some(one_path_parent_left[3].clone().unwrap())
    );

    // Loop re-entry has a cleanup block before the back-edge; fixed-point header stays clean.
    let loop_cleanup = compare_cleanup_cfg(
        vec![vec![1], vec![2, 4], vec![3], vec![1], vec![]],
        vec![
            vec![],
            vec![],
            vec![Event::Create(0), Event::Create(1), Event::Create(2)],
            vec![Event::EndId(1), Event::EndId(0), Event::EndId(2)],
            vec![],
        ],
    );
    assert_eq!(loop_cleanup[1], Some(clean.clone()));
    assert_eq!(loop_cleanup[3], Some(active.clone()));
    assert_eq!(loop_cleanup[4], Some(clean.clone()));

    // Child is ended before parent on one path; the other path runs complete lexical cleanup.
    let parent_child_paths = compare_cleanup_cfg(
        vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        vec![
            vec![Event::Create(0), Event::Create(1)],
            vec![Event::EndId(1), Event::EndId(0)],
            vec![Event::EndId(1), Event::EndId(0)],
            vec![],
            vec![],
        ],
    );
    assert_eq!(parent_child_paths[3], Some(clean.clone()));
    // Return/break/continue edge shapes share the same state transfer but have distinct CFG routes.
    let return_cleanup = compare_cleanup_cfg(
        vec![vec![1], vec![2], vec![]],
        vec![
            vec![Event::Create(0), Event::Create(1)],
            vec![Event::EndId(1), Event::EndId(0)],
            vec![],
        ],
    );
    assert_eq!(return_cleanup[2], Some(clean.clone()));
    let break_cleanup = compare_cleanup_cfg(
        vec![vec![1], vec![2, 3], vec![3], vec![]],
        vec![
            vec![Event::Create(0), Event::Create(2)],
            vec![Event::EndId(0), Event::EndId(2)],
            vec![],
            vec![],
        ],
    );
    assert_eq!(break_cleanup[3], Some(clean.clone()));
    let continue_cleanup = compare_cleanup_cfg(
        vec![vec![1], vec![2, 3], vec![1], vec![]],
        vec![
            vec![],
            vec![],
            vec![Event::Create(1), Event::EndId(1)],
            vec![],
        ],
    );
    assert_eq!(continue_cleanup[1], Some(clean.clone()));
}

#[test]
fn oracle_join_and_transfer_properties_hold_exhaustively_on_small_states() {
    let states = [
        OracleState::default(),
        OracleState {
            may: [0].into_iter().collect(),
            must: [0].into_iter().collect(),
        },
        OracleState {
            may: [1].into_iter().collect(),
            must: BTreeSet::new(),
        },
        OracleState {
            may: [0, 1].into_iter().collect(),
            must: [1].into_iter().collect(),
        },
    ];
    for a in &states {
        assert_eq!(oracle_join(&[a.clone(), a.clone()]), *a);
        for b in &states {
            assert_eq!(
                oracle_join(&[a.clone(), b.clone()]),
                oracle_join(&[b.clone(), a.clone()])
            );
            for c in &states {
                assert_eq!(
                    oracle_join(&[oracle_join(&[a.clone(), b.clone()]), c.clone()]),
                    oracle_join(&[a.clone(), oracle_join(&[b.clone(), c.clone()])])
                );
            }
        }
    }
    let inputs = states;
    let events = [
        Event::Shared,
        Event::Exclusive,
        Event::End,
        Event::ReadOwner,
        Event::WriteOwner,
        Event::MoveOwner,
    ];
    for input in &inputs {
        for event in events {
            let first = oracle_transfer(&[event], input);
            assert_eq!(first, oracle_transfer(&[event], input));
            if matches!(
                event,
                Event::ReadOwner | Event::WriteOwner | Event::MoveOwner
            ) {
                assert_eq!(first, *input);
            }
        }
    }
}

#[test]
fn production_join_properties_and_unreachable_isolation() {
    let states = [
        LoanFlow::default(),
        LoanFlow {
            maybe_active: [LoanId(0)].into_iter().collect(),
            definitely_active: [LoanId(0)].into_iter().collect(),
            definitely_held: BTreeSet::new(),
        },
        LoanFlow {
            maybe_active: [LoanId(1)].into_iter().collect(),
            definitely_active: BTreeSet::new(),
            definitely_held: BTreeSet::new(),
        },
    ];
    for a in &states {
        assert_eq!(join_loan_flows([a, a]), Some(a.clone()));
        for b in &states {
            assert_eq!(join_loan_flows([a, b]), join_loan_flows([b, a]));
            for c in &states {
                let left = join_loan_flows([a, b]).and_then(|ab| join_loan_flows([&ab, c]));
                let right = join_loan_flows([b, c]).and_then(|bc| join_loan_flows([a, &bc]));
                assert_eq!(left, right);
            }
        }
    }
    let edges = vec![vec![1], vec![], vec![]];
    let events = vec![
        vec![],
        vec![Event::Shared],
        vec![Event::Exclusive, Event::End],
    ];
    let graph = production_graph(&edges, &events);
    let reachable = reachable_blocks(&graph);
    let actual = solve_loan_flow(&graph, &reachable);
    let reference = oracle_solve(&edges, &events);
    assert_eq!(reachable.len(), 2);
    assert!(actual.masuk[2].is_none());
    assert!(reference[2].is_none());
    assert!(actual.masuk[1].as_ref().unwrap().maybe_active.is_empty());
    assert_eq!(
        actual.keluar[1].as_ref().unwrap().maybe_active,
        [LoanId(0)].into_iter().collect()
    );
}

#[derive(Clone, Copy, Debug)]
enum OEvent {
    Declare(usize),
    Move(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OJoin {
    Branch,
    Header,
    Exit,
    General,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OState {
    Live,
    Moved(usize),
    Maybe(usize, OJoin),
}
type OMap = BTreeMap<usize, OState>;
fn ojoin(a: OState, b: OState, kind: OJoin) -> OState {
    use OState::*;
    match (a, b) {
        (x, y) if x == y => x,
        (Live, Live) => Live,
        (Live, Moved(s)) | (Moved(s), Live) => Maybe(s, kind),
        (Moved(a), Moved(b)) => Moved(a.min(b)),
        (Maybe(a, ja), Maybe(b, jb)) => {
            if (a, ja as u8) <= (b, jb as u8) {
                Maybe(a, ja)
            } else {
                Maybe(b, jb)
            }
        }
        (Maybe(s, j), _) | (_, Maybe(s, j)) => Maybe(s, j),
    }
}
fn ojoin_maps(states: &[OMap], kind: OJoin) -> Option<OMap> {
    if states.is_empty() {
        return None;
    }
    let mut out = OMap::new();
    for state in states {
        for (id, value) in state {
            out.entry(*id)
                .and_modify(|old| *old = ojoin(*old, *value, kind))
                .or_insert(*value);
        }
    }
    Some(out)
}
fn otransfer(events: &[(OEvent, usize)], input: &OMap) -> OMap {
    let mut out = input.clone();
    for (event, span) in events {
        match event {
            OEvent::Declare(id) => {
                out.insert(*id, OState::Live);
            }
            OEvent::Move(id) if out.get(id) == Some(&OState::Live) => {
                out.insert(*id, OState::Moved(*span));
            }
            OEvent::Move(_) => {}
        }
    }
    out
}
fn osolve(
    edges: &[Vec<usize>],
    joins: &[OJoin],
    events: &[Vec<(OEvent, usize)>],
) -> (Vec<Option<OMap>>, Vec<Option<OMap>>) {
    let reach = oracle_reachable(edges);
    let mut ins = vec![None; edges.len()];
    let mut outs = vec![None; edges.len()];
    ins[0] = Some([(0, OState::Live)].into_iter().collect());
    for _ in 0..edges.len() * 16 + 16 {
        let old = (ins.clone(), outs.clone());
        for n in 0..edges.len() {
            if !reach.contains(&n) {
                continue;
            }
            if n != 0 {
                let preds = edges
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.contains(&n))
                    .filter_map(|(p, _)| outs[p].clone())
                    .collect::<Vec<_>>();
                if let Some(joined) = ojoin_maps(&preds, joins[n]) {
                    ins[n] = Some(joined)
                }
            }
            if let Some(state) = &ins[n] {
                outs[n] = Some(otransfer(&events[n], state))
            }
        }
        if old == (ins.clone(), outs.clone()) {
            return (ins, outs);
        }
    }
    panic!("ownership oracle tidak konvergen")
}
fn owner_graph(
    edges: &[Vec<usize>],
    joins: &[OJoin],
    events: &[Vec<(OEvent, usize)>],
) -> ControlFlowGraph {
    let blocks = edges
        .iter()
        .enumerate()
        .map(|(n, s)| BasicBlock {
            id: BasicBlockId(n),
            span: None,
            instructions: events[n]
                .iter()
                .map(|(e, pos)| Instruction {
                    kind: match e {
                        OEvent::Declare(id) => InstructionKind::Declare(BindingId(*id)),
                        OEvent::Move(id) => InstructionKind::MovePlace(BindingId(*id)),
                    },
                    span: Span {
                        mulai: *pos,
                        akhir: *pos + 1,
                        baris: 1,
                        kolom: *pos,
                    },
                    place: None,
                })
                .collect(),
            terminator: Some(match s.as_slice() {
                [] => Terminator::Exit,
                [x] => Terminator::Goto {
                    target: BasicBlockId(*x),
                    span: None,
                },
                [a, b] => Terminator::Branch {
                    then_block: BasicBlockId(*a),
                    else_block: BasicBlockId(*b),
                    span: Span::default(),
                },
                _ => panic!("out degree"),
            }),
            successors: s.iter().copied().map(BasicBlockId).collect(),
            predecessors: edges
                .iter()
                .enumerate()
                .filter(|(_, v)| v.contains(&n))
                .map(|(i, _)| BasicBlockId(i))
                .collect(),
            join_kind: match joins[n] {
                OJoin::Branch => Some(JoinKind::Branch),
                OJoin::Header => Some(JoinKind::LoopHeader),
                OJoin::Exit => Some(JoinKind::LoopExit),
                OJoin::General => None,
            },
        })
        .collect();
    ControlFlowGraph {
        blocks,
        entry: BasicBlockId(0),
        exit: BasicBlockId(edges.len() - 1),
        bindings: vec![
            Binding {
                id: BindingId(0),
                name: "param".into(),
                declaration: Span::default(),
                ty: None,
            },
            Binding {
                id: BindingId(1),
                name: "local-a".into(),
                declaration: Span::default(),
                ty: None,
            },
            Binding {
                id: BindingId(2),
                name: "local-b".into(),
                declaration: Span::default(),
                ty: None,
            },
            Binding {
                id: BindingId(3),
                name: "local-c".into(),
                declaration: Span::default(),
                ty: None,
            },
        ],
        parameter_bindings: vec![BindingId(0)],
        loans: vec![],
        borrower_loans: HashMap::new(),
        holder_loans: HashMap::new(),
    }
}
fn oseq() -> Vec<Vec<OEvent>> {
    // Four simultaneous bindings: one live parameter and three locals.
    let alphabet = [
        OEvent::Move(0),
        OEvent::Declare(1),
        OEvent::Move(1),
        OEvent::Declare(2),
        OEvent::Move(2),
        OEvent::Declare(3),
        OEvent::Move(3),
    ];
    let mut all = vec![vec![]];
    let mut frontier = vec![vec![]];
    for _ in 0..3 {
        let next = frontier
            .iter()
            .flat_map(|p| {
                alphabet.iter().map(move |e| {
                    let mut x = p.clone();
                    x.push(*e);
                    x
                })
            })
            .collect::<Vec<_>>();
        all.extend(next.iter().cloned());
        frontier = next
    }
    all
}
fn oevents(seq: &[OEvent], count: usize) -> Vec<Vec<(OEvent, usize)>> {
    let mut out = vec![vec![]; count];
    for (i, e) in seq.iter().copied().enumerate() {
        let b = i % count;
        let span = b * 100 + out[b].len() + 1;
        out[b].push((e, span))
    }
    out
}
fn production_omap(state: &Option<StatusBlock>) -> Option<OMap> {
    state.as_ref().map(|s| {
        // This oracle models binding-level ownership; projection moves are
        // verified by the dedicated field-ownership regressions.
        s.bindings
            .iter()
            .map(|(id, v)| {
                (
                    id.0,
                    match v {
                        StatusPindah::Hidup => OState::Live,
                        StatusPindah::Dipindah(sp) => OState::Moved(sp.mulai),
                        StatusPindah::MungkinDipindah { pada, melalui } => OState::Maybe(
                            pada.mulai,
                            match melalui {
                                JoinKind::Branch => OJoin::Branch,
                                JoinKind::LoopHeader => OJoin::Header,
                                JoinKind::LoopExit => OJoin::Exit,
                                JoinKind::General => OJoin::General,
                            },
                        ),
                    },
                )
            })
            .collect()
    })
}
#[test]
fn independent_ownership_oracle_checks_fixed_point_states() {
    let graphs = [
        (vec![vec![1], vec![]], vec![OJoin::General; 2]),
        (
            vec![vec![1, 2], vec![3], vec![3], vec![]],
            vec![
                OJoin::General,
                OJoin::General,
                OJoin::General,
                OJoin::Branch,
            ],
        ),
        (
            vec![vec![1], vec![2, 3], vec![1], vec![]],
            vec![OJoin::General, OJoin::Header, OJoin::General, OJoin::Exit],
        ),
    ];
    let sequences = oseq();
    let mut count = 0;
    for (edges, joins) in &graphs {
        for seq in &sequences {
            let events = oevents(seq, edges.len());
            let (ri, ro) = osolve(edges, joins, &events);
            let cfg = owner_graph(edges, joins, &events);
            let reach = reachable_blocks(&cfg);
            let actual = solve_fixed_point(&cfg, &reach);
            for n in 0..edges.len() {
                assert_eq!(
                    production_omap(&actual.masuk[n]),
                    ri[n],
                    "in edges={edges:?} events={events:?} block={n}"
                );
                assert_eq!(
                    production_omap(&actual.keluar[n]),
                    ro[n],
                    "out edges={edges:?} events={events:?} block={n}"
                )
            }
            count += 1
        }
    }
    assert_eq!(count, 1200)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SemKind {
    Shared,
    Exclusive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SemAccess {
    Read,
    Write,
    Move,
}
#[derive(Clone, Copy, Debug)]
enum SemEvent {
    Borrow {
        kind: SemKind,
        parent: Option<usize>,
    },
    End(usize),
    Owner(SemAccess),
    Borrower {
        id: usize,
        access: SemAccess,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reject {
    Conflict,
    Inactive,
    Ended,
    ParentUnavailable,
    Suspended,
    ReborrowSuspended,
    ExclusiveFromShared,
    SharedRule,
    BorrowerMove,
    OwnerConflict,
    ParentHasChild,
    MovedOwner,
}
#[derive(Clone, Debug)]
struct SemLoan {
    kind: SemKind,
    parent: Option<usize>,
    active: bool,
}
#[derive(Clone, Debug, Default)]
struct SemModel {
    loans: Vec<SemLoan>,
}

impl SemModel {
    fn has_conflicting_child(&self, parent_id: usize) -> bool {
        self.loans.iter().any(|child| {
            child.active
                && child.parent == Some(parent_id)
                && (self.loans[parent_id].kind == SemKind::Exclusive
                    || child.kind == SemKind::Exclusive)
        })
    }

    fn blocks_reborrow(&self, parent_id: usize, new_kind: SemKind) -> bool {
        self.loans.iter().any(|child| {
            child.active
                && child.parent == Some(parent_id)
                && (new_kind == SemKind::Exclusive || child.kind == SemKind::Exclusive)
        })
    }

    fn apply(&mut self, event: SemEvent) -> Result<(), Reject> {
        match event {
            SemEvent::Borrow { kind, parent } => {
                if let Some(parent_id) = parent {
                    let Some(parent_loan) = self.loans.get(parent_id) else {
                        return Err(Reject::ParentUnavailable);
                    };
                    if !parent_loan.active {
                        return Err(Reject::ParentUnavailable);
                    }
                    if parent_loan.kind == SemKind::Shared && kind == SemKind::Exclusive {
                        return Err(Reject::ExclusiveFromShared);
                    }
                    if self.blocks_reborrow(parent_id, kind) {
                        return Err(Reject::ReborrowSuspended);
                    }
                }
                let lineage = |mut cursor: Option<usize>, ancestor: usize, loans: &[SemLoan]| {
                    while let Some(id) = cursor {
                        if id == ancestor {
                            return true;
                        }
                        cursor = loans[id].parent;
                    }
                    false
                };
                if self.loans.iter().enumerate().any(|(old_id, old)| {
                    old.active
                        && !parent.is_some_and(|p| {
                            lineage(Some(p), old_id, &self.loans)
                                || lineage(Some(old_id), p, &self.loans)
                        })
                        && (kind == SemKind::Exclusive || old.kind == SemKind::Exclusive)
                }) {
                    return Err(Reject::Conflict);
                }
                self.loans.push(SemLoan {
                    kind,
                    parent,
                    active: true,
                });
                Ok(())
            }
            SemEvent::End(id) => {
                let Some(loan) = self.loans.get(id) else {
                    return Err(Reject::Ended);
                };
                if !loan.active {
                    return Err(Reject::Ended);
                }
                if self
                    .loans
                    .iter()
                    .any(|child| child.active && child.parent == Some(id))
                {
                    return Err(Reject::ParentHasChild);
                }
                self.loans[id].active = false;
                Ok(())
            }
            SemEvent::Owner(access) => {
                if self.loans.iter().any(|loan| {
                    loan.active
                        && match access {
                            SemAccess::Read => loan.kind == SemKind::Exclusive,
                            SemAccess::Write | SemAccess::Move => true,
                        }
                }) {
                    Err(Reject::OwnerConflict)
                } else {
                    Ok(())
                }
            }
            SemEvent::Borrower { id, access } => {
                let Some(loan) = self.loans.get(id) else {
                    return Err(Reject::Inactive);
                };
                if !loan.active {
                    return Err(Reject::Inactive);
                }
                if self.has_conflicting_child(id) {
                    return Err(Reject::Suspended);
                }
                match access {
                    SemAccess::Read => Ok(()),
                    SemAccess::Write if loan.kind == SemKind::Exclusive => Ok(()),
                    SemAccess::Write => Err(Reject::SharedRule),
                    SemAccess::Move => Err(Reject::BorrowerMove),
                }
            }
        }
    }
}

fn rejection_code(reason: Reject) -> &'static str {
    match reason {
        Reject::Conflict => "VUE-LOAN-010",
        Reject::Inactive => "VUE-LOAN-012",
        Reject::Ended => "VUE-LOAN-011",
        Reject::ParentUnavailable => "VUE-LOAN-021",
        Reject::Suspended => "VUE-LOAN-020",
        Reject::ReborrowSuspended => "VUE-LOAN-021",
        Reject::ExclusiveFromShared => "VUE-LOAN-018",
        Reject::SharedRule => "VUE-LOAN-013",
        Reject::BorrowerMove => "VUE-LOAN-014",
        Reject::OwnerConflict => "VUE-LOAN-015",
        Reject::ParentHasChild => "VUE-LOAN-019",
        Reject::MovedOwner => "VUE-PERIFY-001",
    }
}

fn render_sem_program(initial: SemKind, events: &[SemEvent]) -> String {
    let mut statements = vec!["ubah o = 1".to_owned()];
    let mut borrower_kinds = vec![initial];
    statements.push(format!(
        "ubah r0 = {} o",
        if initial == SemKind::Shared {
            "karyawan"
        } else {
            "direktur"
        }
    ));
    for (event_index, event) in events.iter().enumerate() {
        match *event {
            SemEvent::Borrow { kind, parent } => {
                let id = borrower_kinds.len();
                let owner = parent.map_or_else(|| "o".to_owned(), |p| format!("r{p}"));
                statements.push(format!(
                    "ubah r{id} = {} {owner}",
                    if kind == SemKind::Shared {
                        "karyawan"
                    } else {
                        "direktur"
                    }
                ));
                borrower_kinds.push(kind);
            }
            SemEvent::End(id) => statements.push(format!("resign r{id}")),
            SemEvent::Owner(SemAccess::Read) => statements.push("vout(o)".into()),
            SemEvent::Owner(SemAccess::Write) => statements.push("o = 2".into()),
            SemEvent::Owner(SemAccess::Move) => {
                statements.push(format!("buat gone{event_index} = akuisisi o"))
            }
            SemEvent::Borrower {
                id,
                access: SemAccess::Read,
            } => statements.push(format!("vout(r{id})")),
            SemEvent::Borrower {
                id,
                access: SemAccess::Write,
            } => statements.push(format!("r{id} = 2")),
            SemEvent::Borrower {
                id,
                access: SemAccess::Move,
            } => statements.push(format!("buat gone{event_index} = akuisisi r{id}")),
        }
    }
    format!("fungsi utama() hasil void {{ {} }}", statements.join("; "))
}

fn compare_semantics(initial: SemKind, events: &[SemEvent]) -> Result<(), Reject> {
    let mut oracle = SemModel::default();
    oracle.apply(SemEvent::Borrow {
        kind: initial,
        parent: None,
    })?;
    for event in events {
        oracle.apply(*event)?;
    }
    Ok(())
}

#[test]
fn independent_semantic_oracle_differentially_checks_linear_operations() {
    let alphabet = [
        SemEvent::Borrow {
            kind: SemKind::Shared,
            parent: None,
        },
        SemEvent::Borrow {
            kind: SemKind::Exclusive,
            parent: None,
        },
        SemEvent::End(0),
        SemEvent::Owner(SemAccess::Read),
        SemEvent::Owner(SemAccess::Write),
        SemEvent::Owner(SemAccess::Move),
        SemEvent::Borrower {
            id: 0,
            access: SemAccess::Read,
        },
        SemEvent::Borrower {
            id: 0,
            access: SemAccess::Write,
        },
        SemEvent::Borrower {
            id: 0,
            access: SemAccess::Move,
        },
    ];
    let mut configurations = 0usize;
    let mut accept = 0usize;
    let mut reject = 0usize;
    let mut false_acceptance = 0usize;
    let mut false_rejection = 0usize;
    let mut diagnostic_mismatch = 0usize;
    let manifest = differential_manifest();
    assert_eq!(SEMANTIC_GENERATOR_VERSION, "p2.4-v1");
    for (initial_index, initial) in [SemKind::Shared, SemKind::Exclusive]
        .into_iter()
        .enumerate()
    {
        let mut sequences = vec![Vec::new()];
        sequences.extend(alphabet.iter().map(|event| vec![*event]));
        for first in alphabet {
            for second in alphabet {
                sequences.push(vec![first, second]);
            }
        }
        for (sequence_index, events) in sequences.into_iter().enumerate() {
            let case_id = initial_index * 91 + sequence_index + 1;
            let expected = compare_semantics(initial, &events);
            let source = render_sem_program(initial, &events);
            let actual = crate::compile(&vie_syntax::parse(&source).unwrap())
                .err()
                .map(|error| error.kode);
            let (expected_decision, expected_diagnostics) = match expected {
                Ok(()) => ("accept", Vec::new()),
                Err(reason) => ("reject", vec![rejection_code(reason)]),
            };
            let (observed_decision, observed_diagnostics) = match actual {
                None => ("accept", Vec::new()),
                Some(code) => ("reject", vec![code]),
            };
            let status = if expected_diagnostics == observed_diagnostics {
                "VERIFIED"
            } else {
                "PARTIAL"
            };
            assert_manifest_case(
                &manifest,
                &format!("DIFF-LIN-{case_id:03}"),
                expected_decision,
                &expected_diagnostics,
                observed_decision,
                &observed_diagnostics,
                status,
            );
            match expected {
                Ok(()) => {
                    if let Some(code) = actual {
                        false_rejection += 1;
                        panic!("false rejection #{false_rejection} ({code}): {source}");
                    }
                    accept += 1;
                }
                Err(reason) => {
                    match actual {
                        None => {
                            false_acceptance += 1;
                            panic!("false acceptance #{false_acceptance} ({reason:?}): {source}");
                        }
                        Some(code) if code == rejection_code(reason) => {}
                        Some(code) => {
                            // The front-end move checker can reject a later read
                            // before Perify reports the earlier borrowing conflict.
                            diagnostic_mismatch += 1;
                            eprintln!(
                                "DIAG-MISMATCH DIFF-LIN-{case_id:03}: expected={:?}/{} actual={code}: {source}",
                                reason,
                                rejection_code(reason)
                            );
                        }
                    }
                    reject += 1;
                }
            }
            configurations += 1;
        }
    }
    assert_eq!(configurations, 182);
    assert_eq!(accept + reject, configurations);
    assert_eq!(false_acceptance, 0);
    assert_eq!(false_rejection, 0);
    println!(
        "P2.4 semantic differential: {configurations} cases, {diagnostic_mismatch} current diagnostic differences"
    );
}

#[derive(Clone, Copy, Debug)]
enum MultiEvent {
    Borrow {
        owner: usize,
        kind: SemKind,
        parent: Option<usize>,
    },
    End(usize),
    Owner {
        owner: usize,
        access: SemAccess,
    },
}
#[derive(Clone, Debug)]
struct MultiLoan {
    owner: usize,
    kind: SemKind,
    parent: Option<usize>,
    active: bool,
}
#[derive(Default)]
struct MultiOwnerModel {
    loans: Vec<MultiLoan>,
    moved_owners: BTreeSet<usize>,
}
impl MultiOwnerModel {
    fn ancestor(&self, mut loan: Option<usize>, target: usize) -> bool {
        while let Some(id) = loan {
            if id == target {
                return true;
            }
            loan = self.loans[id].parent;
        }
        false
    }
    fn apply(&mut self, event: MultiEvent) -> Result<(), Reject> {
        match event {
            MultiEvent::Borrow {
                owner,
                kind,
                parent,
            } => {
                if parent.is_none() && self.moved_owners.contains(&owner) {
                    return Err(Reject::MovedOwner);
                }
                if let Some(id) = parent {
                    let Some(p) = self.loans.get(id) else {
                        return Err(Reject::ParentUnavailable);
                    };
                    if !p.active || p.owner != owner {
                        return Err(Reject::ParentUnavailable);
                    }
                    if p.kind == SemKind::Shared && kind == SemKind::Exclusive {
                        return Err(Reject::ExclusiveFromShared);
                    }
                    if self.loans.iter().any(|child| {
                        child.active
                            && child.parent == Some(id)
                            && (kind == SemKind::Exclusive || child.kind == SemKind::Exclusive)
                    }) {
                        return Err(Reject::ReborrowSuspended);
                    }
                }
                if self.loans.iter().enumerate().any(|(old_id, old)| {
                    old.active
                        && old.owner == owner
                        && !parent.is_some_and(|p| {
                            self.ancestor(Some(p), old_id) || self.ancestor(Some(old_id), p)
                        })
                        && (kind == SemKind::Exclusive || old.kind == SemKind::Exclusive)
                }) {
                    return Err(Reject::Conflict);
                }
                self.loans.push(MultiLoan {
                    owner,
                    kind,
                    parent,
                    active: true,
                });
                Ok(())
            }
            MultiEvent::End(id) => {
                let Some(loan) = self.loans.get(id) else {
                    return Err(Reject::Ended);
                };
                if !loan.active {
                    return Err(Reject::Ended);
                }
                if self
                    .loans
                    .iter()
                    .any(|child| child.active && child.parent == Some(id))
                {
                    return Err(Reject::ParentHasChild);
                }
                self.loans[id].active = false;
                Ok(())
            }
            MultiEvent::Owner { owner, access } => {
                if self.moved_owners.contains(&owner) {
                    return Err(Reject::MovedOwner);
                }
                if self.loans.iter().any(|loan| {
                    loan.active
                        && loan.owner == owner
                        && match access {
                            SemAccess::Read => loan.kind == SemKind::Exclusive,
                            SemAccess::Write | SemAccess::Move => true,
                        }
                }) {
                    Err(Reject::OwnerConflict)
                } else {
                    if access == SemAccess::Move {
                        self.moved_owners.insert(owner);
                    }
                    Ok(())
                }
            }
        }
    }
}
fn multi_reference(events: &[MultiEvent]) -> Result<(), Reject> {
    let mut model = MultiOwnerModel::default();
    for event in events {
        model.apply(*event)?;
    }
    for id in (0..model.loans.len()).rev() {
        if model.loans[id].active {
            model.apply(MultiEvent::End(id))?;
        }
    }
    Ok(())
}
fn render_multi_owner(events: &[MultiEvent]) -> String {
    let mut out = vec!["ubah ownerA = 1".to_owned(), "ubah ownerB = 2".to_owned()];
    let mut loan_index = 0usize;
    for (index, event) in events.iter().enumerate() {
        match *event {
            MultiEvent::Borrow {
                owner,
                kind,
                parent,
            } => {
                let id = loan_index;
                loan_index += 1;
                let base = parent.map_or_else(
                    || {
                        if owner == 0 {
                            "ownerA".to_owned()
                        } else {
                            "ownerB".to_owned()
                        }
                    },
                    |p| format!("r{p}"),
                );
                let syntax = match kind {
                    SemKind::Shared => "vpin",
                    SemKind::Exclusive => "vpinm",
                };
                let binding = if kind == SemKind::Shared {
                    "buat"
                } else {
                    "ubah"
                };
                out.push(format!("{binding} r{id} = {syntax} {base}"));
            }
            MultiEvent::End(id) => out.push(format!("vakh r{id}")),
            MultiEvent::Owner {
                owner,
                access: SemAccess::Read,
            } => out.push(format!(
                "vout({})",
                if owner == 0 { "ownerA" } else { "ownerB" }
            )),
            MultiEvent::Owner {
                owner,
                access: SemAccess::Write,
            } => out.push(format!(
                "{} = {}",
                if owner == 0 { "ownerA" } else { "ownerB" },
                index + 10
            )),
            MultiEvent::Owner {
                owner,
                access: SemAccess::Move,
            } => out.push(format!(
                "buat gone{index} = vlih {}",
                if owner == 0 { "ownerA" } else { "ownerB" }
            )),
        }
    }
    // Cleanup remaining loans from child to parent without repeating explicit vakh.
    let ended: HashSet<usize> = events
        .iter()
        .filter_map(|event| match event {
            MultiEvent::End(id) => Some(*id),
            _ => None,
        })
        .collect();
    for id in (0..loan_index).rev() {
        if !ended.contains(&id) {
            out.push(format!("vakh r{id}"));
        }
    }
    format!("fungsi utama() hasil void {{ {} }}", out.join("; "))
}
#[test]
fn independent_two_owner_model_checks_binding_and_loan_isolation() {
    let alphabet = [
        MultiEvent::Borrow {
            owner: 0,
            kind: SemKind::Shared,
            parent: None,
        },
        MultiEvent::Borrow {
            owner: 0,
            kind: SemKind::Exclusive,
            parent: None,
        },
        MultiEvent::Borrow {
            owner: 1,
            kind: SemKind::Shared,
            parent: None,
        },
        MultiEvent::Borrow {
            owner: 1,
            kind: SemKind::Exclusive,
            parent: None,
        },
        MultiEvent::Owner {
            owner: 0,
            access: SemAccess::Read,
        },
        MultiEvent::Owner {
            owner: 0,
            access: SemAccess::Write,
        },
        MultiEvent::Owner {
            owner: 0,
            access: SemAccess::Move,
        },
        MultiEvent::Owner {
            owner: 1,
            access: SemAccess::Read,
        },
        MultiEvent::Owner {
            owner: 1,
            access: SemAccess::Write,
        },
        MultiEvent::Owner {
            owner: 1,
            access: SemAccess::Move,
        },
    ];
    // Exhaust all ordered length-three sequences containing a borrow and a move.
    // Every case therefore exercises owner state, root-place identity, and loan rules.
    let mut cases = Vec::new();
    for a in alphabet {
        for b in alphabet {
            for c in alphabet {
                let sequence = vec![a, b, c];
                let has_borrow = sequence
                    .iter()
                    .any(|event| matches!(event, MultiEvent::Borrow { .. }));
                let has_move = sequence.iter().any(|event| {
                    matches!(
                        event,
                        MultiEvent::Owner {
                            access: SemAccess::Move,
                            ..
                        }
                    )
                });
                if has_borrow && has_move {
                    cases.push(sequence);
                }
            }
        }
    }
    assert_eq!(cases.len(), 336);
    // Explicit parent/child and ordering scenarios complement the generated set.
    cases.extend([
        vec![
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Exclusive,
                parent: None,
            },
            MultiEvent::Borrow {
                owner: 1,
                kind: SemKind::Exclusive,
                parent: None,
            },
            MultiEvent::Owner {
                owner: 1,
                access: SemAccess::Write,
            },
        ],
        vec![
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Exclusive,
                parent: None,
            },
            MultiEvent::Borrow {
                owner: 1,
                kind: SemKind::Exclusive,
                parent: None,
            },
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Shared,
                parent: Some(0),
            },
            MultiEvent::Owner {
                owner: 1,
                access: SemAccess::Move,
            },
            MultiEvent::End(2),
            MultiEvent::End(0),
            MultiEvent::End(1),
        ],
        vec![
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Shared,
                parent: None,
            },
            MultiEvent::Borrow {
                owner: 1,
                kind: SemKind::Shared,
                parent: None,
            },
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Exclusive,
                parent: Some(0),
            },
        ],
        vec![
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Exclusive,
                parent: None,
            },
            MultiEvent::Borrow {
                owner: 0,
                kind: SemKind::Shared,
                parent: Some(0),
            },
            MultiEvent::End(0),
        ],
    ]);
    let mut accept = 0;
    let mut reject = 0;
    for (index, events) in cases.iter().enumerate() {
        let expected = multi_reference(events).is_ok();
        let source = render_multi_owner(events);
        let parsed = vie_syntax::parse(&source)
            .unwrap_or_else(|error| panic!("multi-owner source parse: {error}: {source}"));
        let actual = crate::compile(&parsed).is_ok();
        let case_id = format!("ORACLE-MIX-{index:03}");
        assert_eq!(
            actual, expected,
            "{case_id}: reference decision differs: {events:?}; source={source}"
        );
        println!(
            "MEGA_ORACLE_CASE {case_id} expected={} actual={} status=PASS",
            if expected { "ACCEPT" } else { "REJECT" },
            if actual { "ACCEPT" } else { "REJECT" }
        );
        let shadow = crate::perify_shadow(&parsed)
            .unwrap_or_else(|error| panic!("shadow HIR invalid: {error}: {source}"));
        assert!(
            shadow.mismatches.is_empty(),
            "{case_id}: AST/HIR mismatch {:?}: {source}",
            shadow.mismatches
        );
        assert_eq!(
            shadow.matching_traces, shadow.functions,
            "{case_id}: trace mismatch: {source}"
        );
        if expected { accept += 1 } else { reject += 1 }
    }
    assert_eq!(cases.len(), 340);
    assert_eq!(accept + reject, cases.len());
    println!(
        "MEGA_ORACLE_SUMMARY cases={} accepted={} rejected={}",
        cases.len(),
        accept,
        reject
    );
}

#[test]
fn independent_oracle_differentially_checks_reborrow_and_suspension() {
    use SemEvent::{Borrow, Borrower, End, Owner};
    let cases = [
        (
            SemKind::Shared,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
            ],
        ),
        (
            SemKind::Exclusive,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
            ],
        ),
        (
            SemKind::Exclusive,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                Borrower {
                    id: 0,
                    access: SemAccess::Read,
                },
            ],
        ),
        (
            SemKind::Exclusive,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                End(1),
                Borrower {
                    id: 0,
                    access: SemAccess::Write,
                },
                End(0),
            ],
        ),
        (
            SemKind::Exclusive,
            vec![
                Borrow {
                    kind: SemKind::Exclusive,
                    parent: Some(0),
                },
                Borrow {
                    kind: SemKind::Exclusive,
                    parent: Some(1),
                },
                Borrower {
                    id: 2,
                    access: SemAccess::Write,
                },
                End(2),
                End(1),
                End(0),
            ],
        ),
        (
            SemKind::Shared,
            vec![Borrow {
                kind: SemKind::Exclusive,
                parent: Some(0),
            }],
        ),
        (
            SemKind::Exclusive,
            vec![
                End(0),
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
            ],
        ),
        (
            SemKind::Exclusive,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                Borrower {
                    id: 0,
                    access: SemAccess::Read,
                },
            ],
        ),
        (
            SemKind::Shared,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: None,
                },
                End(0),
                Borrower {
                    id: 1,
                    access: SemAccess::Read,
                },
                Owner(SemAccess::Read),
            ],
        ),
        (
            SemKind::Exclusive,
            vec![
                Borrow {
                    kind: SemKind::Shared,
                    parent: Some(0),
                },
                Owner(SemAccess::Read),
            ],
        ),
    ];
    let mut compared = 0;
    let manifest = differential_manifest();
    assert_eq!(SEMANTIC_GENERATOR_VERSION, "p2.4-v1");
    for (case_index, (initial, events)) in cases.into_iter().enumerate() {
        let case_id = case_index + 1;
        let expected = compare_semantics(initial, &events);
        let source = render_sem_program(initial, &events);
        let actual = crate::compile(&vie_syntax::parse(&source).unwrap())
            .err()
            .map(|error| error.kode);
        let (expected_decision, expected_diagnostics) = match expected {
            Ok(()) => ("accept", Vec::new()),
            Err(reason) => ("reject", vec![rejection_code(reason)]),
        };
        let (observed_decision, observed_diagnostics) = match actual {
            None => ("accept", Vec::new()),
            Some(code) => ("reject", vec![code]),
        };
        assert_manifest_case(
            &manifest,
            &format!("DIFF-REB-{case_id:03}"),
            expected_decision,
            &expected_diagnostics,
            observed_decision,
            &observed_diagnostics,
            "VERIFIED",
        );
        match expected {
            Ok(()) => {
                assert!(
                    actual.is_none(),
                    "DIFF-REB-{case_id:03} false rejection: {source}; got {actual:?}"
                );
            }
            Err(reason) => {
                assert_eq!(
                    actual,
                    Some(rejection_code(reason)),
                    "DIFF-REB-{case_id:03} {reason:?}; {source}"
                );
            }
        }
        compared += 1;
    }
    assert_eq!(compared, 10);
}

#[derive(Clone, Copy)]
enum IsolatedLoanEvent {
    OwnerRead,
    OwnerWrite,
    OwnerMove,
    BorrowerRead,
    BorrowerWrite,
    BorrowerMove,
}

#[test]
fn production_loan_checker_isolated_diagnostic_variance_cases() {
    let cases: [(
        &str,
        BorrowKind,
        IsolatedLoanEvent,
        IsolatedLoanEvent,
        &str,
        &str,
    ); 12] = [
        (
            "DIFF-LIN-059",
            BorrowKind::Shared,
            IsolatedLoanEvent::OwnerMove,
            IsolatedLoanEvent::OwnerRead,
            "DIFF-LOAN-001",
            "VUE-LOAN-015",
        ),
        (
            "DIFF-LIN-060",
            BorrowKind::Shared,
            IsolatedLoanEvent::OwnerMove,
            IsolatedLoanEvent::OwnerWrite,
            "DIFF-LOAN-002",
            "VUE-LOAN-015",
        ),
        (
            "DIFF-LIN-061",
            BorrowKind::Shared,
            IsolatedLoanEvent::OwnerMove,
            IsolatedLoanEvent::OwnerMove,
            "DIFF-LOAN-003",
            "VUE-LOAN-015",
        ),
        (
            "DIFF-LIN-089",
            BorrowKind::Shared,
            IsolatedLoanEvent::BorrowerMove,
            IsolatedLoanEvent::BorrowerRead,
            "DIFF-LOAN-004",
            "VUE-LOAN-014",
        ),
        (
            "DIFF-LIN-090",
            BorrowKind::Shared,
            IsolatedLoanEvent::BorrowerMove,
            IsolatedLoanEvent::BorrowerWrite,
            "DIFF-LOAN-005",
            "VUE-LOAN-014",
        ),
        (
            "DIFF-LIN-091",
            BorrowKind::Shared,
            IsolatedLoanEvent::BorrowerMove,
            IsolatedLoanEvent::BorrowerMove,
            "DIFF-LOAN-006",
            "VUE-LOAN-014",
        ),
        (
            "DIFF-LIN-150",
            BorrowKind::Exclusive,
            IsolatedLoanEvent::OwnerMove,
            IsolatedLoanEvent::OwnerRead,
            "DIFF-LOAN-007",
            "VUE-LOAN-015",
        ),
        (
            "DIFF-LIN-151",
            BorrowKind::Exclusive,
            IsolatedLoanEvent::OwnerMove,
            IsolatedLoanEvent::OwnerWrite,
            "DIFF-LOAN-008",
            "VUE-LOAN-015",
        ),
        (
            "DIFF-LIN-152",
            BorrowKind::Exclusive,
            IsolatedLoanEvent::OwnerMove,
            IsolatedLoanEvent::OwnerMove,
            "DIFF-LOAN-009",
            "VUE-LOAN-015",
        ),
        (
            "DIFF-LIN-180",
            BorrowKind::Exclusive,
            IsolatedLoanEvent::BorrowerMove,
            IsolatedLoanEvent::BorrowerRead,
            "DIFF-LOAN-010",
            "VUE-LOAN-014",
        ),
        (
            "DIFF-LIN-181",
            BorrowKind::Exclusive,
            IsolatedLoanEvent::BorrowerMove,
            IsolatedLoanEvent::BorrowerWrite,
            "DIFF-LOAN-011",
            "VUE-LOAN-014",
        ),
        (
            "DIFF-LIN-182",
            BorrowKind::Exclusive,
            IsolatedLoanEvent::BorrowerMove,
            IsolatedLoanEvent::BorrowerMove,
            "DIFF-LOAN-012",
            "VUE-LOAN-014",
        ),
    ];
    let manifest = differential_manifest();
    let mut loan_ids = BTreeSet::new();

    for (source_id, kind, first, second, test_id, target_diagnostic) in cases {
        assert!(
            loan_ids.insert(test_id),
            "duplicate isolated test ID {test_id}"
        );
        let source_pattern = match (first, second) {
            (IsolatedLoanEvent::OwnerMove, IsolatedLoanEvent::OwnerRead) => {
                "[Owner(Move), Owner(Read)]"
            }
            (IsolatedLoanEvent::OwnerMove, IsolatedLoanEvent::OwnerWrite) => {
                "[Owner(Move), Owner(Write)]"
            }
            (IsolatedLoanEvent::OwnerMove, IsolatedLoanEvent::OwnerMove) => {
                "[Owner(Move), Owner(Move)]"
            }
            (IsolatedLoanEvent::BorrowerMove, IsolatedLoanEvent::BorrowerRead) => {
                "[Borrower { id: 0, access: Move }, Borrower { id: 0, access: Read }]"
            }
            (IsolatedLoanEvent::BorrowerMove, IsolatedLoanEvent::BorrowerWrite) => {
                "[Borrower { id: 0, access: Move }, Borrower { id: 0, access: Write }]"
            }
            (IsolatedLoanEvent::BorrowerMove, IsolatedLoanEvent::BorrowerMove) => {
                "[Borrower { id: 0, access: Move }, Borrower { id: 0, access: Move }]"
            }
            _ => unreachable!("bounded fixtures have recognized event pairs"),
        };
        let marker = format!("id = \"{source_id}\"");
        let pos = manifest
            .find(&marker)
            .unwrap_or_else(|| panic!("manifest missing {source_id}"));
        let start = manifest[..pos].rfind("[[case]]").expect("case header");
        let end = manifest[pos..]
            .find("\n[[case]]")
            .map_or(manifest.len(), |n| pos + n);
        let record = &manifest[start..end];
        assert!(
            record.contains(&format!("source_pattern = \"{source_pattern}\"")),
            "{source_id}: event pattern drift"
        );
        assert!(
            record.contains(&format!("independent_loan_test_id = \"{test_id}\"")),
            "{source_id}: test ID drift"
        );
        assert!(record.contains("independent_loan_source_test = \"crates/vie-compiler/src/perify/loan_oracle.rs::production_loan_checker_isolated_diagnostic_variance_cases\""), "{source_id}: direct production test source drift");
        assert!(
            record.contains("expected_decision = \"REJECT\""),
            "{source_id}: decision contract drift"
        );
        assert!(
            record.contains(&format!("expected_target = \"{target_diagnostic}\"")),
            "{source_id}: target diagnostic drift"
        );
        assert!(
            record.contains("expected_current = \"VUE-PERIFY-001\""),
            "{source_id}: current diagnostic drift"
        );
        assert!(
            record.contains(&format!("observed_diagnostic = \"{target_diagnostic}\"")),
            "{source_id}: pipeline observation drift"
        );
        assert!(
            record.contains("transition_status = \"PASS_TARGET_RESOLVED\""),
            "{source_id}: transition status drift"
        );
        assert!(
            record.contains("loan_checker_decision = \"REJECT\""),
            "{source_id}: isolated decision not recorded"
        );
        assert!(
            record.contains(&format!(
                "loan_checker_diagnostic = \"{target_diagnostic}\""
            )),
            "{source_id}: isolated diagnostic not recorded"
        );
        assert!(
            record.contains("loan_checker_status = \"LOAN_CHECKER_REJECTS_EXPECTED\""),
            "{source_id}: isolated result not recorded"
        );

        let owner = BindingId(0);
        let borrower = BindingId(1);
        let access = |event| match event {
            IsolatedLoanEvent::OwnerRead => InstructionKind::ReadPlace(owner),
            IsolatedLoanEvent::OwnerWrite => InstructionKind::WritePlace(owner),
            IsolatedLoanEvent::OwnerMove => InstructionKind::MovePlace(owner),
            IsolatedLoanEvent::BorrowerRead => InstructionKind::ReadPlace(borrower),
            IsolatedLoanEvent::BorrowerWrite => InstructionKind::WritePlace(borrower),
            IsolatedLoanEvent::BorrowerMove => InstructionKind::MovePlace(borrower),
        };
        let loan_id = LoanId(0);
        let mut borrower_loans = HashMap::new();
        borrower_loans.insert(borrower, loan_id);
        let event_span = |column| Span {
            mulai: column - 1,
            akhir: column,
            baris: 1,
            kolom: column,
        };
        let block = BasicBlock {
            id: BasicBlockId(0),
            span: None,
            instructions: vec![
                Instruction {
                    kind: match kind {
                        BorrowKind::Shared => InstructionKind::CreateSharedLoan(loan_id),
                        BorrowKind::Exclusive => InstructionKind::CreateExclusiveLoan(loan_id),
                    },
                    span: event_span(1),
                    place: None,
                },
                Instruction {
                    kind: access(first),
                    span: event_span(2),
                    place: None,
                },
                Instruction {
                    kind: access(second),
                    span: event_span(3),
                    place: None,
                },
            ],
            terminator: Some(Terminator::Exit),
            successors: Vec::new(),
            predecessors: Vec::new(),
            join_kind: None,
        };
        let cfg = ControlFlowGraph {
            blocks: vec![block],
            entry: BasicBlockId(0),
            exit: BasicBlockId(0),
            bindings: vec![
                Binding {
                    id: owner,
                    name: "owner".into(),
                    declaration: Span::default(),
                    ty: None,
                },
                Binding {
                    id: borrower,
                    name: "borrower".into(),
                    declaration: Span::default(),
                    ty: None,
                },
            ],
            parameter_bindings: Vec::new(),
            loans: vec![Loan {
                id: loan_id,
                owner,
                borrower,
                place: Place {
                    binding: owner,
                    projections: Vec::new(),
                },
                kind,
                origin: Span::default(),
                parent: None,
                state: LoanState::Active,
            }],
            borrower_loans,
            holder_loans: HashMap::new(),
        };
        let loan_diagnostics = diagnostics_loans(&cfg, &[Some(LoanFlow::default())]);
        let observed_decision = if loan_diagnostics.is_empty() {
            "ACCEPT"
        } else {
            "REJECT"
        };
        let observed_diagnostic = loan_diagnostics.first().map(|diagnostic| diagnostic.kode);
        let status = match (observed_decision, observed_diagnostic) {
            ("ACCEPT", _) => "LOAN_CHECKER_ACCEPTS",
            ("REJECT", Some(code)) if code == target_diagnostic => "LOAN_CHECKER_REJECTS_EXPECTED",
            ("REJECT", Some(_)) => "LOAN_CHECKER_REJECTS_OTHER",
            _ => "TEST_HARNESS_INVALID",
        };
        println!(
            "P2.6_LOAN|{test_id}|{source_id}|{status}|{}",
            observed_diagnostic.unwrap_or("UNKNOWN")
        );
        assert_eq!(
            status,
            "LOAN_CHECKER_REJECTS_EXPECTED",
            "{test_id} {source_id}: diagnostic={observed_diagnostic:?}; diagnostics={:?}",
            loan_diagnostics.iter().map(|d| d.kode).collect::<Vec<_>>()
        );
    }
    assert_eq!(loan_ids.len(), 12);
}

// Cleanup audit oracle: enumerate bounded concrete paths and project them at
// graph nodes. Unlike either production dataflow solver, this does not join
// while traversing or iterate to a fixed point.
#[derive(Clone, Copy, Debug)]
enum JointEvent {
    Declare(usize),
    Move(usize),
    Create(usize),
    End(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PathOwner {
    Alive,
    Moved(usize),
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct ConcreteJointState {
    owners: BTreeMap<usize, PathOwner>,
    active_loans: BTreeSet<usize>,
}
#[derive(Clone, Copy, Debug, Default)]
struct PathStats {
    explored_prefixes: usize,
    completed_paths: usize,
    depth_pruned_prefixes: usize,
    unreachable_nodes: usize,
    candidate_state_combinations: usize,
    unreachable_state_combinations: usize,
    max_depth: usize,
}
#[derive(Clone, Debug, Default)]
struct JointProjection {
    stats: PathStats,
    owners_in: Vec<Option<BTreeMap<usize, u8>>>,
    owners_out: Vec<Option<BTreeMap<usize, u8>>>,
    loans_in: Vec<Option<OracleState>>,
    loans_out: Vec<Option<OracleState>>,
    suspended_in: Vec<Option<OracleState>>,
    suspended_out: Vec<Option<OracleState>>,
    terminal_loan_paths: Vec<BTreeSet<usize>>,
}
fn project_owners(paths: &[ConcreteJointState]) -> Option<BTreeMap<usize, u8>> {
    if paths.is_empty() {
        return None;
    }
    let ids = paths
        .iter()
        .flat_map(|path| path.owners.keys().copied())
        .collect::<BTreeSet<_>>();
    let mut result = BTreeMap::new();
    for id in ids {
        let states = paths
            .iter()
            .filter_map(|path| path.owners.get(&id))
            .map(|state| match state {
                PathOwner::Alive => 0,
                PathOwner::Moved(_) => 1,
            })
            .collect::<BTreeSet<_>>();
        if let Some(first) = states.first() {
            result.insert(id, if states.len() == 1 { *first } else { 2 });
        }
    }
    Some(result)
}
fn reference_suspended(active: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut suspended = BTreeSet::new();
    // Reference fixture contract: L0 is exclusive root, L1 shared child of L0,
    // and L2 is an unrelated exclusive root.
    for child in active {
        let parent = match child {
            1 => Some(0),
            _ => None,
        };
        let parent_exclusive = matches!(parent, Some(0));
        let child_exclusive = matches!(child, 0 | 2);
        if let Some(parent) = parent
            && (parent_exclusive || child_exclusive)
        {
            suspended.insert(parent);
        }
    }
    suspended
}
fn project_suspended(paths: &[ConcreteJointState]) -> Option<OracleState> {
    if paths.is_empty() {
        return None;
    }
    let mut may = BTreeSet::new();
    let mut must = reference_suspended(&paths[0].active_loans);
    for path in paths {
        let state = reference_suspended(&path.active_loans);
        may.extend(state.iter().copied());
        must.retain(|loan| state.contains(loan));
    }
    Some(OracleState { may, must })
}
fn project_loans(paths: &[ConcreteJointState]) -> Option<OracleState> {
    if paths.is_empty() {
        return None;
    }
    let mut may = BTreeSet::new();
    let mut must = paths[0].active_loans.clone();
    for path in paths {
        may.extend(path.active_loans.iter().copied());
        must.retain(|loan| path.active_loans.contains(loan));
    }
    Some(OracleState { may, must })
}
fn joint_reference(edges: &[Vec<usize>], events: &[Vec<(JointEvent, usize)>]) -> JointProjection {
    let n = edges.len();
    let mut incoming = vec![Vec::<ConcreteJointState>::new(); n];
    let mut outgoing = vec![Vec::<ConcreteJointState>::new(); n];
    let mut todo = vec![(
        0usize,
        0usize,
        ConcreteJointState {
            owners: [(0, PathOwner::Alive)].into_iter().collect(),
            active_loans: BTreeSet::new(),
        },
    )];
    // Explicit whole-path depth bound: at most three graph-size traversals.
    // The audit loop cases close each local loan before the back edge.
    let mut stats = PathStats::default();
    let mut terminal_loan_paths = Vec::new();
    while let Some((node, depth, mut state)) = todo.pop() {
        if depth > n * 3 {
            stats.depth_pruned_prefixes += 1;
            continue;
        }
        stats.explored_prefixes += 1;
        stats.max_depth = stats.max_depth.max(depth);
        incoming[node].push(state.clone());
        for (event, pos) in &events[node] {
            match event {
                JointEvent::Declare(id) => {
                    state.owners.insert(*id, PathOwner::Alive);
                }
                JointEvent::Move(id) if state.owners.get(id) == Some(&PathOwner::Alive) => {
                    state.owners.insert(*id, PathOwner::Moved(*pos));
                }
                JointEvent::Move(_) => {}
                JointEvent::Create(id) => {
                    state.active_loans.insert(*id);
                }
                JointEvent::End(id) => {
                    state.active_loans.remove(id);
                }
            }
        }
        outgoing[node].push(state.clone());
        if edges[node].is_empty() {
            stats.completed_paths += 1;
            terminal_loan_paths.push(state.active_loans.clone());
        }
        for succ in edges[node].iter().rev() {
            todo.push((*succ, depth + 1, state.clone()));
        }
    }
    stats.unreachable_nodes = incoming.iter().filter(|states| states.is_empty()).count();
    let distinct_states = incoming
        .iter()
        .map(|paths| {
            paths
                .iter()
                .map(|state| {
                    (
                        state
                            .owners
                            .iter()
                            .map(|(id, owner)| {
                                (
                                    *id,
                                    match owner {
                                        PathOwner::Alive => 0u8,
                                        PathOwner::Moved(_) => 1u8,
                                    },
                                )
                            })
                            .collect::<BTreeMap<_, _>>(),
                        state.active_loans.clone(),
                    )
                })
                .collect::<BTreeSet<_>>()
                .len()
        })
        .sum::<usize>();
    // Six binding slots (0..=5), each absent/Alive/Moved, and 3 active-loan bits.
    stats.candidate_state_combinations = n * 3usize.pow(6) * 2usize.pow(3);
    stats.unreachable_state_combinations = stats
        .candidate_state_combinations
        .saturating_sub(distinct_states);
    JointProjection {
        stats,
        owners_in: incoming.iter().map(|p| project_owners(p)).collect(),
        owners_out: outgoing.iter().map(|p| project_owners(p)).collect(),
        loans_in: incoming.iter().map(|p| project_loans(p)).collect(),
        loans_out: outgoing.iter().map(|p| project_loans(p)).collect(),
        suspended_in: incoming.iter().map(|p| project_suspended(p)).collect(),
        suspended_out: outgoing.iter().map(|p| project_suspended(p)).collect(),
        terminal_loan_paths,
    }
}
fn joint_cfg(
    edges: &[Vec<usize>],
    joins: &[OJoin],
    events: &[Vec<(JointEvent, usize)>],
) -> ControlFlowGraph {
    let mut cfg = owner_graph(edges, joins, &vec![vec![]; edges.len()]);
    cfg.exit = BasicBlockId(
        edges
            .iter()
            .position(Vec::is_empty)
            .expect("cleanup fixture has one explicit exit"),
    );
    cfg.bindings.extend((4..=5).map(|id| Binding {
        id: BindingId(id),
        name: format!("cleanup-{id}"),
        declaration: Span::default(),
        ty: None,
    }));
    cfg.loans = vec![
        Loan {
            id: LoanId(0),
            owner: BindingId(0),
            borrower: BindingId(1),
            place: Place {
                binding: BindingId(0),
                projections: vec![],
            },
            kind: BorrowKind::Shared,
            origin: Span::default(),
            parent: None,
            state: LoanState::Active,
        },
        Loan {
            id: LoanId(1),
            owner: BindingId(1),
            borrower: BindingId(2),
            place: Place {
                binding: BindingId(0),
                projections: vec![],
            },
            kind: BorrowKind::Shared,
            origin: Span::default(),
            parent: Some(LoanId(0)),
            state: LoanState::Active,
        },
        Loan {
            id: LoanId(2),
            owner: BindingId(3),
            borrower: BindingId(4),
            place: Place {
                binding: BindingId(3),
                projections: vec![],
            },
            kind: BorrowKind::Exclusive,
            origin: Span::default(),
            parent: None,
            state: LoanState::Active,
        },
    ];
    cfg.borrower_loans = [
        (BindingId(1), LoanId(0)),
        (BindingId(2), LoanId(1)),
        (BindingId(4), LoanId(2)),
    ]
    .into_iter()
    .collect();
    for (block, block_events) in cfg.blocks.iter_mut().zip(events) {
        block.instructions = block_events
            .iter()
            .map(|(event, pos)| Instruction {
                kind: match event {
                    JointEvent::Declare(id) => InstructionKind::Declare(BindingId(*id)),
                    JointEvent::Move(id) => InstructionKind::MovePlace(BindingId(*id)),
                    JointEvent::Create(id) => InstructionKind::ReborrowPlace(LoanId(*id)),
                    JointEvent::End(id) => InstructionKind::EndLoan {
                        id: LoanId(*id),
                        explicit: false,
                    },
                },
                span: Span {
                    mulai: *pos,
                    akhir: *pos + 1,
                    baris: 1,
                    kolom: *pos,
                },
                place: None,
            })
            .collect();
    }
    cfg
}
fn cleanup_ownership_lattice(state: &Option<OMap>) -> Option<BTreeMap<usize, u8>> {
    state.as_ref().map(|map| {
        map.iter()
            .map(|(id, value)| {
                (
                    *id,
                    match value {
                        OState::Live => 0,
                        OState::Moved(_) => 1,
                        OState::Maybe(_, _) => 2,
                    },
                )
            })
            .collect()
    })
}
fn run_joint_cleanup_case(
    name: &str,
    edges: Vec<Vec<usize>>,
    joins: Vec<OJoin>,
    events: Vec<Vec<(JointEvent, usize)>>,
) -> JointProjection {
    let expected = joint_reference(&edges, &events);
    let expected_cleanup_valid = expected.terminal_loan_paths.iter().all(BTreeSet::is_empty);
    assert_eq!(
        expected_cleanup_valid,
        name != "nested-parent-before-child-invalid",
        "{name}: fixture cleanup classification must be explicit; terminal={:?}",
        expected.terminal_loan_paths
    );
    let mut cfg = joint_cfg(&edges, &joins, &events);
    if name == "return-nested" {
        cfg.blocks[1].terminator = Some(Terminator::Return {
            target: cfg.exit,
            span: Span::default(),
        });
    }
    let reachable = reachable_blocks(&cfg);
    let own = solve_fixed_point(&cfg, &reachable);
    let loans = solve_loan_flow(&cfg, &reachable);
    let cleanup_check = verify_cleanup_exit(&cfg, &loans);
    if expected_cleanup_valid {
        assert!(
            cleanup_check.is_ok(),
            "{name}: complete cleanup rejected: {cleanup_check:?}"
        );
    } else {
        assert_eq!(cleanup_check.unwrap_err().kode, "VUE-CFG-026", "{name}");
    }
    for node in 0..edges.len() {
        assert_eq!(
            cleanup_ownership_lattice(&production_omap(&own.masuk[node])),
            expected.owners_in[node],
            "{name}: ownership input at node {node}; edges={edges:?} events={events:?}"
        );
        assert_eq!(
            cleanup_ownership_lattice(&production_omap(&own.keluar[node])),
            expected.owners_out[node],
            "{name}: ownership output after cleanup at node {node}; edges={edges:?} events={events:?}"
        );
        let norm = |s: &Option<LoanFlow>| {
            s.as_ref().map(|v| OracleState {
                may: v.maybe_active.iter().map(|x| x.0).collect(),
                must: v.definitely_active.iter().map(|x| x.0).collect(),
            })
        };
        assert_eq!(
            norm(&loans.masuk[node]),
            expected.loans_in[node],
            "{name}: loan input at node {node}; edges={edges:?} events={events:?}"
        );
        assert_eq!(
            norm(&loans.keluar[node]),
            expected.loans_out[node],
            "{name}: loan output after cleanup at node {node}; edges={edges:?} events={events:?}"
        );
    }
    expected
}
#[test]
fn independent_cleanup_ownership_and_loan_path_oracle_checks_every_node() {
    use JointEvent::*;
    let g = OJoin::General;
    let b = OJoin::Branch;
    let h = OJoin::Header;
    let x = OJoin::Exit;
    let decl = |id| (Declare(id), id + 10);
    let mov = |id, pos| (Move(id), pos);
    let create = |id| (Create(id), 30 + id);
    let end = |id| (End(id), 40 + id);
    let cases = [
        (
            "nested-scope",
            vec![vec![1], vec![2], vec![3], vec![]],
            vec![g; 4],
            vec![
                vec![decl(1), decl(2), create(0), create(1)],
                vec![end(1)],
                vec![end(0)],
                vec![],
            ],
        ),
        (
            "return-nested",
            vec![vec![1], vec![2], vec![]],
            vec![g; 3],
            vec![
                vec![decl(1), decl(2), create(0)],
                vec![mov(2, 72), end(0)],
                vec![],
            ],
        ),
        (
            "branch-move-cleanup-merge",
            vec![vec![1, 2], vec![3], vec![3], vec![4], vec![5], vec![]],
            vec![g, g, g, b, g, g],
            vec![
                vec![create(0), create(2)],
                vec![mov(0, 81), end(0)],
                vec![end(2)],
                vec![],
                vec![end(0), end(2)],
                vec![],
            ],
        ),
        (
            "multiple-owner-loans",
            vec![vec![1], vec![2], vec![3], vec![4], vec![]],
            vec![g; 5],
            vec![
                vec![decl(5), create(0), create(2)],
                vec![mov(5, 91)],
                vec![end(2)],
                vec![end(0)],
                vec![],
            ],
        ),
        (
            "loop-local-cleanup-continue-break",
            vec![
                vec![1],
                vec![2, 5],
                vec![3],
                vec![4, 6],
                vec![1],
                vec![],
                vec![5],
            ],
            vec![g, h, g, b, g, x, g],
            vec![
                vec![decl(1)],
                vec![],
                vec![decl(2), create(0)],
                vec![],
                vec![end(0)],
                vec![],
                vec![end(0)],
            ],
        ),
        (
            "nested-parent-before-child-invalid",
            vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
            vec![g, g, g, b, g],
            vec![
                vec![create(0), create(1), create(2)],
                vec![end(1), end(0), end(2)],
                vec![end(0), end(2)],
                vec![],
                vec![],
            ],
        ),
        (
            "move-before-return-cleanup",
            vec![vec![1], vec![2], vec![]],
            vec![g; 3],
            vec![vec![decl(1), create(0)], vec![mov(0, 101), end(0)], vec![]],
        ),
        (
            "branch-different-cleanup-exit",
            vec![
                vec![1, 2],
                vec![3],
                vec![3],
                vec![4, 5],
                vec![6],
                vec![6],
                vec![],
            ],
            vec![g, g, g, b, g, g, x],
            vec![
                vec![decl(1)],
                vec![create(0)],
                vec![create(2)],
                vec![],
                vec![end(0), end(2)],
                vec![end(2), end(0)],
                vec![],
            ],
        ),
    ];
    let mut aggregate = PathStats::default();
    for (name, edges, joins, events) in cases {
        let result = run_joint_cleanup_case(name, edges, joins, events);
        aggregate.explored_prefixes += result.stats.explored_prefixes;
        aggregate.completed_paths += result.stats.completed_paths;
        aggregate.depth_pruned_prefixes += result.stats.depth_pruned_prefixes;
        aggregate.unreachable_nodes += result.stats.unreachable_nodes;
        aggregate.candidate_state_combinations += result.stats.candidate_state_combinations;
        aggregate.unreachable_state_combinations += result.stats.unreachable_state_combinations;
        aggregate.max_depth = aggregate.max_depth.max(result.stats.max_depth);
        if name == "branch-move-cleanup-merge" {
            assert_eq!(result.owners_out[3].as_ref().unwrap().get(&0), Some(&2));
            assert_eq!(
                result.loans_out[3],
                Some(OracleState {
                    may: [0, 2].into_iter().collect(),
                    must: BTreeSet::new()
                })
            );
            assert_eq!(result.loans_out[5], Some(OracleState::default()));
        }
        if name == "nested-scope" {
            assert_eq!(
                result.loans_out[1].as_ref().unwrap().may,
                [0].into_iter().collect()
            );
            assert_eq!(result.loans_out[2], Some(OracleState::default()));
            assert_eq!(
                result.suspended_in[1].as_ref().unwrap().may,
                [0].into_iter().collect()
            );
            assert_eq!(result.suspended_out[1], Some(OracleState::default()));
        }
        if name == "nested-parent-before-child-invalid" {
            assert!(
                result
                    .terminal_loan_paths
                    .iter()
                    .any(|state| state.is_empty())
            );
            assert!(
                result
                    .terminal_loan_paths
                    .iter()
                    .any(|state| state == &[1].into_iter().collect())
            );
        }
        if name == "loop-local-cleanup-continue-break" {
            assert_eq!(result.loans_out[4], result.loans_in[1]);
            assert_eq!(result.loans_out[6], Some(OracleState::default()));
            assert_eq!(result.loans_out[5], Some(OracleState::default()));
        }
        if name == "branch-different-cleanup-exit" {
            assert_eq!(
                result.loans_in[3].as_ref().unwrap().may,
                [0, 2].into_iter().collect()
            );
            assert!(result.loans_in[3].as_ref().unwrap().must.is_empty());
            assert_eq!(result.loans_out[6], Some(OracleState::default()));
        }
    }
    println!(
        "cleanup path enumeration stats: {aggregate:?}; depth_limit=3*|V| edges; stop=terminal edge or depth bound"
    );
    assert!(aggregate.explored_prefixes > 0 && aggregate.completed_paths > 0);
    assert!(
        aggregate.depth_pruned_prefixes > 0,
        "loop path bound must be exercised"
    );
    assert_eq!(
        aggregate.unreachable_nodes, 0,
        "all audited CFG nodes should be reachable"
    );
    assert!(aggregate.unreachable_state_combinations > 0);
}

// Separate place/reborrow contract model. It uses independent RefPlace and
// RefProjection types rather than production Place/Projection, and keeps parent
// relations after termination.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum RefProjection {
    Field(u32),
    Tuple(u32),
    Index(u64),
    Dynamic(u64),
    Deref(u64),
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct RefPlace {
    root: usize,
    path: Vec<RefProjection>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefOverlap {
    Separate,
    Same,
    Contains,
    Uncertain,
}
#[derive(Default)]
struct RefLayout {
    // Like production LayoutFacts, a layout proof is scoped to the exact
    // parent projection whose Struct declaration supplied the field indexes.
    separate_fields: BTreeSet<(usize, Vec<RefProjection>, u32, u32)>,
}
fn ref_overlap(a: &RefPlace, b: &RefPlace, layout: &RefLayout) -> RefOverlap {
    if a.root != b.root {
        return RefOverlap::Separate;
    }
    if a.path == b.path {
        return RefOverlap::Same;
    }
    let mut parent = Vec::new();
    for (x, y) in a.path.iter().zip(&b.path) {
        if x == y {
            parent.push(*x);
            continue;
        }
        match (x, y) {
            (RefProjection::Tuple(i), RefProjection::Tuple(j)) if i != j => {
                return RefOverlap::Separate;
            }
            (RefProjection::Index(i), RefProjection::Index(j)) if i != j => {
                return RefOverlap::Separate;
            }
            (RefProjection::Field(i), RefProjection::Field(j))
                if layout.separate_fields.contains(&(
                    a.root,
                    parent.clone(),
                    (*i).min(*j),
                    (*i).max(*j),
                )) =>
            {
                return RefOverlap::Separate;
            }
            (RefProjection::Dynamic(_), RefProjection::Dynamic(_))
            | (RefProjection::Deref(_), _)
            | (_, RefProjection::Deref(_)) => return RefOverlap::Uncertain,
            (RefProjection::Field(_), RefProjection::Field(_))
            | (RefProjection::Field(_), RefProjection::Tuple(_))
            | (RefProjection::Tuple(_), RefProjection::Field(_)) => {
                return RefOverlap::Uncertain;
            }
            _ => return RefOverlap::Contains,
        }
    }
    RefOverlap::Contains
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefKind {
    Shared,
    Exclusive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefLoanState {
    Active,
    Suspended,
    Ended,
}
#[derive(Clone, Debug)]
struct RefLoan {
    owner: usize,
    borrower: usize,
    place: RefPlace,
    kind: RefKind,
    parent: Option<usize>,
    state: RefLoanState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefAccess {
    Read,
    Write,
    Move,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RefReject {
    InvalidParent,
    SharedEscalation,
    SuspendedParent,
    Conflict,
    ParentHasChild,
    Ended,
    AccessDenied,
}
#[derive(Default)]
struct RefLoanModel {
    loans: Vec<RefLoan>,
}
impl RefLoanModel {
    fn ancestors(&self, mut parent: Option<usize>) -> BTreeSet<usize> {
        let mut out = BTreeSet::new();
        while let Some(id) = parent {
            if !out.insert(id) {
                break;
            }
            parent = self.loans.get(id).and_then(|l| l.parent);
        }
        out
    }
    fn borrow(&mut self, loan: RefLoan, layout: &RefLayout) -> Result<(), RefReject> {
        let mut ancestors = BTreeSet::new();
        if let Some(parent_id) = loan.parent {
            let parent = self.loans.get(parent_id).ok_or(RefReject::InvalidParent)?;
            if parent.state == RefLoanState::Ended
                || parent.borrower != loan.owner
                || !matches!(
                    ref_overlap(&parent.place, &loan.place, layout),
                    RefOverlap::Same | RefOverlap::Contains
                )
            {
                return Err(RefReject::InvalidParent);
            }
            if parent.kind == RefKind::Shared && loan.kind == RefKind::Exclusive {
                return Err(RefReject::SharedEscalation);
            }
            ancestors = self.ancestors(Some(parent_id));
            let child_conflict = self.loans.iter().any(|child| {
                child.parent == Some(parent_id)
                    && child.state != RefLoanState::Ended
                    && (loan.kind == RefKind::Exclusive || child.kind == RefKind::Exclusive)
            });
            if parent.state == RefLoanState::Suspended && child_conflict {
                return Err(RefReject::SuspendedParent);
            }
        }
        for (old_id, old) in self.loans.iter().enumerate() {
            if old.state != RefLoanState::Active || ancestors.contains(&old_id) {
                continue;
            }
            if ref_overlap(&old.place, &loan.place, layout) == RefOverlap::Separate {
                continue;
            }
            if old.kind == RefKind::Exclusive || loan.kind == RefKind::Exclusive {
                return Err(RefReject::Conflict);
            }
        }
        if let Some(parent_id) = loan.parent
            && (self.loans[parent_id].kind == RefKind::Exclusive || loan.kind == RefKind::Exclusive)
        {
            self.loans[parent_id].state = RefLoanState::Suspended;
        }
        self.loans.push(RefLoan {
            state: RefLoanState::Active,
            ..loan
        });
        Ok(())
    }
    fn end(&mut self, id: usize) -> Result<(), RefReject> {
        let loan = self.loans.get(id).ok_or(RefReject::Ended)?;
        if loan.state == RefLoanState::Ended {
            return Err(RefReject::Ended);
        }
        if self
            .loans
            .iter()
            .any(|child| child.parent == Some(id) && child.state != RefLoanState::Ended)
        {
            return Err(RefReject::ParentHasChild);
        }
        let parent = loan.parent;
        self.loans[id].state = RefLoanState::Ended;
        if let Some(parent_id) = parent {
            let parent_kind = self.loans[parent_id].kind;
            let pending = self.loans.iter().any(|child| {
                child.parent == Some(parent_id)
                    && child.state != RefLoanState::Ended
                    && (parent_kind == RefKind::Exclusive || child.kind == RefKind::Exclusive)
            });
            if self.loans[parent_id].state == RefLoanState::Suspended && !pending {
                self.loans[parent_id].state = RefLoanState::Active;
            }
        }
        Ok(())
    }
    fn access(
        &self,
        place: &RefPlace,
        access: RefAccess,
        via: Option<usize>,
        layout: &RefLayout,
    ) -> Result<(), RefReject> {
        let ancestors = via
            .and_then(|id| self.loans.get(id))
            .map(|loan| self.ancestors(loan.parent))
            .unwrap_or_default();
        if let Some(id) = via {
            let loan = self.loans.get(id).ok_or(RefReject::AccessDenied)?;
            if loan.state != RefLoanState::Active
                || ref_overlap(place, &loan.place, layout) == RefOverlap::Separate
            {
                return Err(RefReject::AccessDenied);
            }
            if access == RefAccess::Move
                || (access == RefAccess::Write && loan.kind != RefKind::Exclusive)
            {
                return Err(RefReject::AccessDenied);
            }
        }
        for (id, loan) in self.loans.iter().enumerate() {
            if loan.state == RefLoanState::Ended
                || via == Some(id)
                || ancestors.contains(&id)
                || ref_overlap(place, &loan.place, layout) == RefOverlap::Separate
            {
                continue;
            }
            if !(loan.kind == RefKind::Shared && access == RefAccess::Read) {
                return Err(RefReject::AccessDenied);
            }
        }
        Ok(())
    }
}
fn ref_place(root: usize, path: &[RefProjection]) -> RefPlace {
    RefPlace {
        root,
        path: path.to_vec(),
    }
}
fn ref_loan(
    owner: usize,
    borrower: usize,
    place: RefPlace,
    kind: RefKind,
    parent: Option<usize>,
) -> RefLoan {
    RefLoan {
        owner,
        borrower,
        place,
        kind,
        parent,
        state: RefLoanState::Active,
    }
}
fn production_place(place: &RefPlace) -> Place {
    Place {
        binding: BindingId(place.root),
        projections: place
            .path
            .iter()
            .map(|p| match p {
                RefProjection::Field(i) => super::place::Projection::Field(*i),
                RefProjection::Tuple(i) => super::place::Projection::TupleIndex(*i),
                RefProjection::Index(i) => super::place::Projection::ConstantIndex(*i),
                RefProjection::Dynamic(i) => super::place::Projection::DynamicIndex(*i),
                RefProjection::Deref(i) => super::place::Projection::Dereference(*i),
            })
            .collect(),
    }
}
fn production_layout(layout: &RefLayout) -> LayoutFacts {
    let mut facts = LayoutFacts::default();
    for (root, prefix, a, b) in &layout.separate_fields {
        let parent = production_place(&ref_place(*root, prefix));
        facts.prove_disjoint_fields(&parent, *a, *b);
    }
    facts
}
fn production_loan(loan: &RefLoan, id: usize) -> Loan {
    Loan {
        id: LoanId(id),
        owner: BindingId(loan.owner),
        borrower: BindingId(loan.borrower),
        place: production_place(&loan.place),
        kind: match loan.kind {
            RefKind::Shared => BorrowKind::Shared,
            RefKind::Exclusive => BorrowKind::Exclusive,
        },
        origin: Span::default(),
        parent: loan.parent.map(LoanId),
        state: LoanState::Active,
    }
}
#[test]
fn independent_nested_projection_overlap_exhaustive_depth_three() {
    let alphabet = [
        RefProjection::Field(0),
        RefProjection::Field(1),
        RefProjection::Tuple(0),
        RefProjection::Tuple(1),
        RefProjection::Index(0),
        RefProjection::Index(1),
        RefProjection::Dynamic(0),
        RefProjection::Dynamic(1),
        RefProjection::Deref(0),
    ];
    let mut paths = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for prefix in &frontier {
            for projection in alphabet {
                let mut path = prefix.clone();
                path.push(projection);
                paths.push(path.clone());
                next.push(path);
            }
        }
        frontier = next;
    }
    let expected_to_production = |overlap| match overlap {
        RefOverlap::Separate => Overlap::Disjoint,
        RefOverlap::Same => Overlap::Equal,
        RefOverlap::Contains => Overlap::Overlapping,
        RefOverlap::Uncertain => Overlap::Unknown,
    };
    let layout = RefLayout::default();
    let production = production_layout(&layout);
    for left in &paths {
        for right in &paths {
            let left_place = ref_place(0, left);
            let right_place = ref_place(0, right);
            let expected = ref_overlap(&left_place, &right_place, &layout);
            let actual = overlap(
                &production_place(&left_place),
                &production_place(&right_place),
                &production,
            );
            assert_eq!(
                actual,
                expected_to_production(expected),
                "{left:?} vs {right:?}"
            );
        }
    }
    let obj = ref_place(0, &[]);
    let field = ref_place(0, &[RefProjection::Field(0)]);
    let nested = ref_place(0, &[RefProjection::Field(0), RefProjection::Field(1)]);
    let sibling = ref_place(0, &[RefProjection::Field(2)]);
    assert_eq!(ref_overlap(&obj, &nested, &layout), RefOverlap::Contains);
    assert_eq!(ref_overlap(&field, &nested, &layout), RefOverlap::Contains);
    assert_eq!(
        ref_overlap(&field, &sibling, &layout),
        RefOverlap::Uncertain
    );
}

#[test]
fn independent_nested_place_conflict_and_access_matrix() {
    let field = ref_place(0, &[RefProjection::Field(0)]);
    let nested = ref_place(0, &[RefProjection::Field(0), RefProjection::Field(1)]);
    let sibling = ref_place(0, &[RefProjection::Field(1)]);
    let mut layout = RefLayout::default();
    let mut registry_layout = production_layout(&layout);

    // Parent/child place paths overlap. Shared reads coexist; a new exclusive
    // loan through either overlapping route conflicts.
    let mut shared_model = RefLoanModel::default();
    let mut shared_registry = super::loan::LoanRegistry::default();
    let first = ref_loan(0, 1, field.clone(), RefKind::Shared, None);
    assert!(shared_model.borrow(first.clone(), &layout).is_ok());
    assert!(
        shared_registry
            .borrow(production_loan(&first, 0), &registry_layout)
            .is_ok()
    );
    let second = ref_loan(0, 2, nested.clone(), RefKind::Shared, None);
    assert!(shared_model.borrow(second.clone(), &layout).is_ok());
    assert!(
        shared_registry
            .borrow(production_loan(&second, 1), &registry_layout)
            .is_ok()
    );
    assert!(
        shared_registry
            .check_access(
                &production_place(&field),
                super::loan::Access::Read,
                None,
                &registry_layout
            )
            .is_ok()
    );
    assert!(
        shared_registry
            .check_access(
                &production_place(&field),
                super::loan::Access::Write,
                None,
                &registry_layout
            )
            .is_err()
    );
    assert!(
        shared_model
            .access(&field, RefAccess::Read, None, &layout)
            .is_ok()
    );
    assert!(
        shared_model
            .access(&field, RefAccess::Write, None, &layout)
            .is_err()
    );
    assert!(
        shared_model
            .access(&nested, RefAccess::Move, None, &layout)
            .is_err()
    );
    let exclusive = ref_loan(0, 3, nested.clone(), RefKind::Exclusive, None);
    assert_eq!(
        shared_model.borrow(exclusive.clone(), &layout),
        Err(RefReject::Conflict)
    );
    assert!(
        shared_registry
            .borrow(production_loan(&exclusive, 2), &registry_layout)
            .is_err()
    );

    // Proved disjoint sibling fields can host independent exclusive loans.
    layout.separate_fields.insert((0, Vec::new(), 0, 1));
    registry_layout = production_layout(&layout);
    let mut disjoint_model = RefLoanModel::default();
    let mut disjoint_registry = super::loan::LoanRegistry::default();
    let left = ref_loan(0, 1, field.clone(), RefKind::Exclusive, None);
    let right = ref_loan(0, 2, sibling.clone(), RefKind::Exclusive, None);
    assert!(disjoint_model.borrow(left.clone(), &layout).is_ok());
    assert!(
        disjoint_registry
            .borrow(production_loan(&left, 0), &registry_layout)
            .is_ok()
    );
    assert!(disjoint_model.borrow(right.clone(), &layout).is_ok());
    assert!(
        disjoint_registry
            .borrow(production_loan(&right, 1), &registry_layout)
            .is_ok()
    );
    assert!(
        disjoint_registry
            .check_access(
                &production_place(&field),
                super::loan::Access::Read,
                None,
                &registry_layout
            )
            .is_err()
    );
    assert!(
        disjoint_registry
            .check_access(
                &production_place(&field),
                super::loan::Access::Write,
                Some(LoanId(0)),
                &registry_layout
            )
            .is_ok()
    );
    assert!(
        disjoint_registry
            .check_access(
                &production_place(&field),
                super::loan::Access::Move,
                Some(LoanId(0)),
                &registry_layout
            )
            .is_err()
    );
    assert!(
        disjoint_model
            .access(&field, RefAccess::Read, None, &layout)
            .is_err()
    );
    assert!(
        disjoint_model
            .access(&field, RefAccess::Write, Some(0), &layout)
            .is_ok()
    );
    assert!(
        disjoint_model
            .access(&field, RefAccess::Move, Some(0), &layout)
            .is_err()
    );
}

#[test]
fn independent_nested_layout_proofs_are_scoped_to_parent_projection() {
    let mut layout = RefLayout::default();
    let parent_a = ref_place(0, &[RefProjection::Field(0)]);
    let parent_b = ref_place(0, &[RefProjection::Field(1)]);
    let a_left = ref_place(0, &[RefProjection::Field(0), RefProjection::Field(2)]);
    let a_right = ref_place(0, &[RefProjection::Field(0), RefProjection::Field(3)]);
    let b_left = ref_place(0, &[RefProjection::Field(1), RefProjection::Field(2)]);
    let b_right = ref_place(0, &[RefProjection::Field(1), RefProjection::Field(3)]);

    layout
        .separate_fields
        .insert((0, vec![RefProjection::Field(0)], 2, 3));
    assert_eq!(
        ref_overlap(&a_left, &a_right, &layout),
        RefOverlap::Separate
    );
    assert_eq!(
        ref_overlap(&b_left, &b_right, &layout),
        RefOverlap::Uncertain
    );

    let production = production_layout(&layout);
    assert_eq!(
        overlap(
            &production_place(&a_left),
            &production_place(&a_right),
            &production
        ),
        Overlap::Disjoint
    );
    assert_eq!(
        overlap(
            &production_place(&b_left),
            &production_place(&b_right),
            &production
        ),
        Overlap::Unknown
    );

    // A root layout proof cannot be reused for a nested Struct's field indexes.
    let mut root_only = RefLayout::default();
    root_only.separate_fields.insert((0, Vec::new(), 2, 3));
    let root_left = ref_place(0, &[RefProjection::Field(2)]);
    let root_right = ref_place(0, &[RefProjection::Field(3)]);
    assert_eq!(
        ref_overlap(&root_left, &root_right, &root_only),
        RefOverlap::Separate
    );
    assert_eq!(
        ref_overlap(&a_left, &a_right, &root_only),
        RefOverlap::Uncertain
    );
    let root_production = production_layout(&root_only);
    assert_eq!(
        overlap(
            &production_place(&a_left),
            &production_place(&a_right),
            &root_production,
        ),
        Overlap::Unknown
    );

    // A proof on parent A cannot prove disjointness between A and B themselves.
    assert_eq!(
        ref_overlap(&parent_a, &parent_b, &layout),
        RefOverlap::Uncertain
    );
}

#[test]
fn independent_place_and_reborrow_contract_matrix() {
    let mut layout = RefLayout::default();
    let base = ref_place(0, &[]);
    let field_a = ref_place(0, &[RefProjection::Field(1)]);
    let field_b = ref_place(0, &[RefProjection::Field(2)]);
    let tuple_a = ref_place(0, &[RefProjection::Tuple(0)]);
    let tuple_b = ref_place(0, &[RefProjection::Tuple(1)]);
    let dynamic_a = ref_place(0, &[RefProjection::Dynamic(4)]);
    let dynamic_b = ref_place(0, &[RefProjection::Dynamic(5)]);
    let index_a = ref_place(0, &[RefProjection::Index(4)]);
    let index_b = ref_place(0, &[RefProjection::Index(5)]);
    let deref_a = ref_place(0, &[RefProjection::Deref(4)]);
    let deref_b = ref_place(0, &[RefProjection::Deref(5)]);
    let other_root = ref_place(1, &[]);
    let cases = [
        (&base, &base, RefOverlap::Same),
        (&base, &field_a, RefOverlap::Contains),
        (&field_a, &field_b, RefOverlap::Uncertain),
        (&tuple_a, &tuple_b, RefOverlap::Separate),
        (&index_a, &index_b, RefOverlap::Separate),
        (&dynamic_a, &dynamic_b, RefOverlap::Uncertain),
        (&deref_a, &deref_b, RefOverlap::Uncertain),
        (&base, &other_root, RefOverlap::Separate),
    ];
    for (a, b, expected) in cases {
        assert_eq!(ref_overlap(a, b, &layout), expected);
        let mut facts = production_layout(&layout);
        assert_eq!(
            overlap(&production_place(a), &production_place(b), &facts),
            match expected {
                RefOverlap::Same => Overlap::Equal,
                RefOverlap::Contains => Overlap::Overlapping,
                RefOverlap::Separate => Overlap::Disjoint,
                RefOverlap::Uncertain => Overlap::Unknown,
            }
        );
        let _ = &mut facts;
    }
    layout.separate_fields.insert((0, Vec::new(), 1, 2));
    assert_eq!(
        ref_overlap(&field_a, &field_b, &layout),
        RefOverlap::Separate
    );
    assert_eq!(
        overlap(
            &production_place(&field_a),
            &production_place(&field_b),
            &production_layout(&layout)
        ),
        Overlap::Disjoint
    );

    let same = ref_place(0, &[RefProjection::Tuple(0)]);
    let other = ref_place(1, &[RefProjection::Tuple(0)]);
    let mut model = RefLoanModel::default();
    let mut registry = super::loan::LoanRegistry::default();
    for (id, kind, place) in [
        (0, RefKind::Shared, same.clone()),
        (1, RefKind::Shared, same.clone()),
    ] {
        let entry = ref_loan(0, id + 1, place, kind, None);
        let expected = model.borrow(entry.clone(), &layout);
        let actual = registry.borrow(production_loan(&entry, id), &production_layout(&layout));
        assert!(expected.is_ok() && actual.is_ok());
    }
    let exclusive = ref_loan(0, 3, same.clone(), RefKind::Exclusive, None);
    assert_eq!(
        model.borrow(exclusive.clone(), &layout),
        Err(RefReject::Conflict)
    );
    assert!(
        registry
            .borrow(production_loan(&exclusive, 2), &production_layout(&layout))
            .is_err()
    );
    let isolated = ref_loan(1, 4, other, RefKind::Exclusive, None);
    assert!(model.borrow(isolated.clone(), &layout).is_ok());
    assert!(
        registry
            .borrow(production_loan(&isolated, 2), &production_layout(&layout))
            .is_ok()
    );
    assert!(model.access(&same, RefAccess::Read, None, &layout).is_ok());
    assert!(
        registry
            .check_access(
                &production_place(&same),
                super::loan::Access::Read,
                None,
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert_eq!(
        model.access(&same, RefAccess::Write, None, &layout),
        Err(RefReject::AccessDenied)
    );
    assert!(
        registry
            .check_access(
                &production_place(&same),
                super::loan::Access::Write,
                None,
                &production_layout(&layout)
            )
            .is_err()
    );
    assert_eq!(
        model.access(&same, RefAccess::Move, None, &layout),
        Err(RefReject::AccessDenied)
    );
    assert!(
        registry
            .check_access(
                &production_place(&same),
                super::loan::Access::Move,
                None,
                &production_layout(&layout)
            )
            .is_err()
    );
    let mut exclusive_access = RefLoanModel::default();
    assert!(
        exclusive_access
            .borrow(
                ref_loan(0, 1, same.clone(), RefKind::Exclusive, None),
                &layout
            )
            .is_ok()
    );
    assert_eq!(
        exclusive_access.access(&same, RefAccess::Read, None, &layout),
        Err(RefReject::AccessDenied)
    );
    let mut exclusive_registry = super::loan::LoanRegistry::default();
    exclusive_registry
        .borrow(
            production_loan(&ref_loan(0, 1, same.clone(), RefKind::Exclusive, None), 0),
            &production_layout(&layout),
        )
        .unwrap();
    assert!(
        exclusive_registry
            .check_access(
                &production_place(&same),
                super::loan::Access::Read,
                None,
                &production_layout(&layout)
            )
            .is_err()
    );
    assert!(
        model
            .access(&ref_place(8, &[]), RefAccess::Move, None, &layout)
            .is_ok()
    );

    let mut tree = RefLoanModel::default();
    let mut tree_registry = super::loan::LoanRegistry::default();
    let root = ref_loan(0, 1, base.clone(), RefKind::Exclusive, None);
    assert!(tree.borrow(root.clone(), &layout).is_ok());
    assert!(
        tree_registry
            .borrow(production_loan(&root, 0), &production_layout(&layout))
            .is_ok()
    );
    let child = ref_loan(1, 2, base.clone(), RefKind::Shared, Some(0));
    assert!(tree.borrow(child.clone(), &layout).is_ok());
    assert!(
        tree_registry
            .borrow(production_loan(&child, 1), &production_layout(&layout))
            .is_ok()
    );
    assert_eq!(tree_registry.loans()[0].state, LoanState::Suspended);
    assert!(
        tree_registry
            .check_access(
                &production_place(&base),
                super::loan::Access::Read,
                Some(LoanId(0)),
                &production_layout(&layout)
            )
            .is_err()
    );
    assert_eq!(tree.loans[0].state, RefLoanState::Suspended);
    // Active-child access is valid while exclusive ancestors remain suspended.
    assert!(
        tree.access(&base, RefAccess::Read, Some(1), &layout)
            .is_ok()
    );
    assert!(
        tree_registry
            .check_access(
                &production_place(&base),
                super::loan::Access::Read,
                Some(LoanId(1)),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert_eq!(
        tree.access(&base, RefAccess::Read, Some(0), &layout),
        Err(RefReject::AccessDenied)
    );
    assert_eq!(tree.end(0), Err(RefReject::ParentHasChild));
    assert!(tree_registry.end(LoanId(0)).is_err());
    assert!(tree.end(1).is_ok());
    assert!(tree_registry.end(LoanId(1)).is_ok());
    assert_eq!(tree_registry.loans()[0].state, LoanState::Active);
    assert_eq!(tree_registry.loans()[1].state, LoanState::Ended);
    assert_eq!(tree.loans[0].state, RefLoanState::Active);
    assert_eq!(tree.loans[1].state, RefLoanState::Ended); // relation retained after child termination

    let mut shared_tree = RefLoanModel::default();
    let mut shared_registry = super::loan::LoanRegistry::default();
    let shared_root = ref_loan(0, 1, base.clone(), RefKind::Shared, None);
    let shared_child = ref_loan(1, 2, base.clone(), RefKind::Shared, Some(0));
    assert!(shared_tree.borrow(shared_root.clone(), &layout).is_ok());
    assert!(
        shared_registry
            .borrow(
                production_loan(&shared_root, 0),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert!(shared_tree.borrow(shared_child.clone(), &layout).is_ok());
    assert!(
        shared_registry
            .borrow(
                production_loan(&shared_child, 1),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert_eq!(shared_tree.loans[0].state, RefLoanState::Active);
    assert_eq!(shared_registry.loans()[0].state, LoanState::Active);

    let mut siblings = RefLoanModel::default();
    let mut sibling_registry = super::loan::LoanRegistry::default();
    let sibling_root = ref_loan(0, 1, base.clone(), RefKind::Exclusive, None);
    assert!(siblings.borrow(sibling_root.clone(), &layout).is_ok());
    assert!(
        sibling_registry
            .borrow(
                production_loan(&sibling_root, 0),
                &production_layout(&layout)
            )
            .is_ok()
    );
    let sibling_a = ref_loan(1, 2, base.clone(), RefKind::Shared, Some(0));
    let sibling_b = ref_loan(1, 3, base.clone(), RefKind::Shared, Some(0));
    assert!(siblings.borrow(sibling_a.clone(), &layout).is_ok());
    assert!(
        sibling_registry
            .borrow(production_loan(&sibling_a, 1), &production_layout(&layout))
            .is_ok()
    );
    assert!(siblings.borrow(sibling_b.clone(), &layout).is_ok());
    assert!(
        sibling_registry
            .borrow(production_loan(&sibling_b, 2), &production_layout(&layout))
            .is_ok()
    );
    assert!(siblings.end(1).is_ok());
    assert!(sibling_registry.end(LoanId(1)).is_ok());
    assert_eq!(sibling_registry.loans()[0].state, LoanState::Suspended);
    assert_eq!(siblings.loans[0].state, RefLoanState::Suspended);
    assert!(siblings.end(2).is_ok());
    assert!(sibling_registry.end(LoanId(2)).is_ok());
    assert_eq!(sibling_registry.loans()[0].state, LoanState::Active);
    assert_eq!(siblings.loans[0].state, RefLoanState::Active);

    let mut nested = RefLoanModel::default();
    let mut nested_registry = super::loan::LoanRegistry::default();
    let nested_root = ref_loan(0, 1, base.clone(), RefKind::Exclusive, None);
    let nested_child = ref_loan(1, 2, base.clone(), RefKind::Exclusive, Some(0));
    let nested_grandchild = ref_loan(2, 3, base.clone(), RefKind::Shared, Some(1));
    assert!(nested.borrow(nested_root.clone(), &layout).is_ok());
    assert!(
        nested_registry
            .borrow(
                production_loan(&nested_root, 0),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert!(nested.borrow(nested_child.clone(), &layout).is_ok());
    assert!(
        nested_registry
            .borrow(
                production_loan(&nested_child, 1),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert!(nested.borrow(nested_grandchild.clone(), &layout).is_ok());
    assert!(
        nested_registry
            .borrow(
                production_loan(&nested_grandchild, 2),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert_eq!(nested_registry.loans()[0].state, LoanState::Suspended);
    assert_eq!(nested_registry.loans()[1].state, LoanState::Suspended);
    assert_eq!(
        nested.borrow(
            ref_loan(1, 4, base.clone(), RefKind::Shared, Some(0)),
            &layout
        ),
        Err(RefReject::SuspendedParent)
    );
    assert!(nested.end(2).is_ok());
    assert!(nested_registry.end(LoanId(2)).is_ok());
    assert_eq!(nested_registry.loans()[1].state, LoanState::Active);
    assert_eq!(nested.loans[1].state, RefLoanState::Active);
    assert!(nested.end(1).is_ok());
    assert!(nested_registry.end(LoanId(1)).is_ok());
    assert_eq!(nested_registry.loans()[0].state, LoanState::Active);
    assert_eq!(nested.loans[0].state, RefLoanState::Active);

    let mut invalid = RefLoanModel::default();
    let mut invalid_registry = super::loan::LoanRegistry::default();
    let invalid_root = ref_loan(0, 1, base.clone(), RefKind::Shared, None);
    assert!(invalid.borrow(invalid_root.clone(), &layout).is_ok());
    assert!(
        invalid_registry
            .borrow(
                production_loan(&invalid_root, 0),
                &production_layout(&layout)
            )
            .is_ok()
    );
    assert_eq!(
        invalid.borrow(
            ref_loan(7, 2, base.clone(), RefKind::Shared, Some(9)),
            &layout
        ),
        Err(RefReject::InvalidParent)
    );
    assert!(
        invalid_registry
            .borrow(
                production_loan(&ref_loan(7, 2, base.clone(), RefKind::Shared, Some(9)), 1),
                &production_layout(&layout)
            )
            .is_err()
    );
    assert_eq!(
        invalid.borrow(
            ref_loan(1, 2, base.clone(), RefKind::Exclusive, Some(0)),
            &layout
        ),
        Err(RefReject::SharedEscalation)
    );
    assert!(
        invalid_registry
            .borrow(
                production_loan(
                    &ref_loan(1, 2, base.clone(), RefKind::Exclusive, Some(0)),
                    1
                ),
                &production_layout(&layout)
            )
            .is_err()
    );
    assert_eq!(
        invalid.borrow(
            ref_loan(1, 2, ref_place(2, &[]), RefKind::Shared, Some(0)),
            &layout
        ),
        Err(RefReject::InvalidParent)
    );
    assert!(
        invalid_registry
            .borrow(
                production_loan(
                    &ref_loan(1, 2, ref_place(2, &[]), RefKind::Shared, Some(0)),
                    1
                ),
                &production_layout(&layout)
            )
            .is_err()
    );
}
