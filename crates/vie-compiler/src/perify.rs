//! CFG dan analisis aliran-maju ownership Perify untuk subset AST bootstrap.
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use vie_syntax::Span;
#[cfg(not(feature = "strict-hir"))]
use vie_syntax::{Expr, Function, Stmt};

use crate::Diagnostic;
mod hir;
mod loan;
#[cfg(all(test, not(feature = "strict-hir")))]
#[path = "perify/loan_oracle.rs"]
mod loan_oracle;
mod place;
use loan::{BorrowKind, Loan, LoanId, LoanState};
use place::{BindingId, LayoutFacts, Overlap, Place, overlap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct BasicBlockId(usize);

#[derive(Clone, Debug)]
struct Binding {
    id: BindingId,
    name: String,
    declaration: Span,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JoinKind {
    Branch,
    LoopHeader,
    LoopExit,
    General,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InstructionKind {
    Declare(BindingId),
    ReadPlace(BindingId),
    MovePlace(BindingId),
    WritePlace(BindingId),
    CreateSharedLoan(LoanId),
    CreateExclusiveLoan(LoanId),
    ReborrowPlace(LoanId),
    EndLoan { id: LoanId, explicit: bool },
}

#[derive(Clone, Debug)]
struct Instruction {
    kind: InstructionKind,
    span: Span,
}

#[derive(Clone, Debug)]
enum Terminator {
    Goto {
        target: BasicBlockId,
        span: Option<Span>,
    },
    Branch {
        then_block: BasicBlockId,
        else_block: BasicBlockId,
        span: Span,
    },
    Return {
        target: BasicBlockId,
        span: Span,
    },
    Exit,
}

impl Terminator {
    fn successors(&self) -> Vec<BasicBlockId> {
        match self {
            Self::Goto { target, .. } | Self::Return { target, .. } => vec![*target],
            Self::Branch {
                then_block,
                else_block,
                ..
            } => vec![*then_block, *else_block],
            Self::Exit => Vec::new(),
        }
    }

    fn span(&self) -> Option<Span> {
        match self {
            Self::Goto { span, .. } => *span,
            Self::Branch { span, .. } | Self::Return { span, .. } => Some(*span),
            Self::Exit => None,
        }
    }
}

#[derive(Clone, Debug)]
struct BasicBlock {
    id: BasicBlockId,
    span: Option<Span>,
    instructions: Vec<Instruction>,
    terminator: Option<Terminator>,
    successors: Vec<BasicBlockId>,
    predecessors: Vec<BasicBlockId>,
    join_kind: Option<JoinKind>,
}

#[derive(Clone, Debug)]
struct ControlFlowGraph {
    blocks: Vec<BasicBlock>,
    entry: BasicBlockId,
    exit: BasicBlockId,
    bindings: Vec<Binding>,
    parameter_bindings: Vec<BindingId>,
    loans: Vec<Loan>,
    borrower_loans: HashMap<BindingId, LoanId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusPindah {
    Hidup,
    Dipindah(Span),
    MungkinDipindah { pada: Span, melalui: JoinKind },
}

type StatusBlock = BTreeMap<BindingId, StatusPindah>;

#[derive(Clone, Debug)]
struct HasilAnalisis {
    masuk: Vec<Option<StatusBlock>>,
    keluar: Vec<Option<StatusBlock>>,
}

#[derive(Clone, Copy, Debug)]
struct KonteksLoop {
    header: BasicBlockId,
    keluar: BasicBlockId,
    scope_depth: usize,
}

#[cfg(not(feature = "strict-hir"))]
struct PembentukCfg {
    cfg: ControlFlowGraph,
    kini: Option<BasicBlockId>,
    scopes: Vec<HashMap<String, BindingId>>,
    loops: Vec<KonteksLoop>,
}

#[cfg(not(feature = "strict-hir"))]
pub(super) fn analyze(function: &Function) -> Result<(), Diagnostic> {
    run_cfg(build_cfg(function)?)
}

pub(crate) fn analyze_hir(function: &crate::hir::HirFunction) -> Result<(), Diagnostic> {
    run_cfg(hir::build_cfg(function)?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(not(feature = "strict-hir"))]
pub(super) struct ShadowAnalysis {
    pub accepted: bool,
    pub diagnostic: Option<(String, usize, usize)>,
    pub trace: Vec<String>,
    pub category: Option<&'static str>,
}

#[cfg(not(feature = "strict-hir"))]
pub(super) fn compare_ast_hir(
    ast: &Function,
    hir_function: &crate::hir::HirFunction,
) -> (ShadowAnalysis, ShadowAnalysis) {
    let ast_result = build_cfg(ast).map(summarize_cfg);
    let hir_result = hir::build_cfg(hir_function).map(summarize_cfg);
    (
        ast_result.unwrap_or_else(|error| failed_summary(error, "AST analyzer defect")),
        hir_result.unwrap_or_else(|error| failed_summary(error, "HIR analyzer defect")),
    )
}

#[cfg(not(feature = "strict-hir"))]
fn failed_summary(error: Diagnostic, category: &'static str) -> ShadowAnalysis {
    ShadowAnalysis {
        accepted: false,
        diagnostic: Some((error.kode.to_owned(), error.baris, error.kolom)),
        trace: Vec::new(),
        category: Some(category),
    }
}

#[cfg(not(feature = "strict-hir"))]
fn summarize_cfg(cfg: ControlFlowGraph) -> ShadowAnalysis {
    if let Err(error) = verify_cfg(&cfg) {
        return failed_summary(error, "analyzer defect");
    }
    let reachable = reachable_blocks(&cfg);
    let moved = solve_fixed_point(&cfg, &reachable);
    if let Err(error) = verify_dataflow(&cfg, &reachable, &moved) {
        return failed_summary(error, "analyzer defect");
    }
    let loans = solve_loan_flow(&cfg, &reachable);
    if let Err(error) = verify_loan_flow(&cfg, &reachable, &loans) {
        return failed_summary(error, "analyzer defect");
    }
    let diagnostic = first_semantic_diagnostic(&cfg, &moved, &loans)
        .or_else(|| verify_cleanup_exit(&cfg, &loans).err());
    let mut trace = Vec::new();
    for block in &cfg.blocks {
        let events = block
            .instructions
            .iter()
            .map(|instruction| {
                let bind = |id: BindingId| binding_key(&cfg, id);
                let loan = |id: LoanId| loan_key(&cfg, id);
                match instruction.kind {
                    InstructionKind::Declare(id) => format!("declare:{}", bind(id)),
                    InstructionKind::ReadPlace(id) => format!("read:{}", bind(id)),
                    InstructionKind::MovePlace(id) => format!("move:{}", bind(id)),
                    InstructionKind::WritePlace(id) => format!("write:{}", bind(id)),
                    InstructionKind::CreateSharedLoan(id) => format!("shared:{}", loan(id)),
                    InstructionKind::CreateExclusiveLoan(id) => format!("exclusive:{}", loan(id)),
                    InstructionKind::ReborrowPlace(id) => format!("reborrow:{}", loan(id)),
                    InstructionKind::EndLoan { id, explicit } => {
                        format!("end:{}:{explicit}", loan(id))
                    }
                }
            })
            .collect::<Vec<_>>();
        let status = |state: &Option<StatusBlock>| {
            let Some(state) = state else {
                return "unreachable".to_owned();
            };
            let mut values = state
                .iter()
                .map(|(id, value)| {
                    let value = match value {
                        StatusPindah::Hidup => "live".to_owned(),
                        StatusPindah::Dipindah(span) => {
                            format!("moved@{}:{}", span.baris, span.kolom)
                        }
                        StatusPindah::MungkinDipindah { pada, melalui } => {
                            format!("maybe@{}:{}:{melalui:?}", pada.baris, pada.kolom)
                        }
                    };
                    format!("{}={value}", binding_key(&cfg, *id))
                })
                .collect::<Vec<_>>();
            values.sort();
            values.join(",")
        };
        let loan_state = |state: &Option<LoanFlow>| {
            let Some(state) = state else {
                return "unreachable".to_owned();
            };
            let mut maybe = state
                .maybe_active
                .iter()
                .map(|id| loan_key(&cfg, *id))
                .collect::<Vec<_>>();
            let mut must = state
                .definitely_active
                .iter()
                .map(|id| loan_key(&cfg, *id))
                .collect::<Vec<_>>();
            maybe.sort();
            must.sort();
            format!("may=[{}],must=[{}]", maybe.join(","), must.join(","))
        };
        let successors = block
            .successors
            .iter()
            .map(|id| id.0.to_string())
            .collect::<Vec<_>>()
            .join(",");
        trace.push(format!("block{} reach={} succ=[{}] events=[{}] owner_in=[{}] owner_out=[{}] loans_in=[{}] loans_out=[{}]",
            block.id.0, reachable.contains(&block.id), successors, events.join(","),
            status(&moved.masuk[block.id.0]), status(&moved.keluar[block.id.0]),
            loan_state(&loans.masuk[block.id.0]), loan_state(&loans.keluar[block.id.0])));
    }
    ShadowAnalysis {
        accepted: diagnostic.is_none(),
        diagnostic: diagnostic.map(|error| (error.kode.to_owned(), error.baris, error.kolom)),
        trace,
        category: None,
    }
}

#[cfg(not(feature = "strict-hir"))]
fn binding_key(cfg: &ControlFlowGraph, id: BindingId) -> String {
    let binding = &cfg.bindings[id.0];
    format!(
        "{}@{}:{}",
        binding.name, binding.declaration.baris, binding.declaration.kolom
    )
}

#[cfg(not(feature = "strict-hir"))]
fn loan_key(cfg: &ControlFlowGraph, id: LoanId) -> String {
    cfg.loans
        .get(id.0)
        .map(|loan| {
            let parent = loan
                .parent
                .map(|parent| loan_key(cfg, parent))
                .unwrap_or_else(|| "root".to_owned());
            format!(
                "owner={},borrower={},kind={:?},origin={}:{},parent={parent}",
                binding_key(cfg, loan.owner),
                binding_key(cfg, loan.borrower),
                loan.kind,
                loan.origin.baris,
                loan.origin.kolom
            )
        })
        .unwrap_or_else(|| format!("invalid-loan-{}", id.0))
}

fn run_cfg(cfg: ControlFlowGraph) -> Result<(), Diagnostic> {
    verify_cfg(&cfg)?;
    let reachable = reachable_blocks(&cfg);
    let hasil = solve_fixed_point(&cfg, &reachable);
    verify_dataflow(&cfg, &reachable, &hasil)?;
    let loans = solve_loan_flow(&cfg, &reachable);
    verify_loan_flow(&cfg, &reachable, &loans)?;
    if let Some(error) = first_semantic_diagnostic(&cfg, &hasil, &loans) {
        return Err(error);
    }
    verify_cleanup_exit(&cfg, &loans)
}

fn first_semantic_diagnostic(
    cfg: &ControlFlowGraph,
    ownership: &HasilAnalisis,
    loans: &HasilLoan,
) -> Option<Diagnostic> {
    let mut diagnostics = diagnostics_at_fixed_point(cfg, ownership);
    diagnostics.extend(diagnostics_loans(cfg, &loans.masuk));
    diagnostics.sort_by_key(|diagnostic| (diagnostic.baris, diagnostic.kolom));
    diagnostics.into_iter().next()
}

fn verify_cleanup_exit(cfg: &ControlFlowGraph, loans: &HasilLoan) -> Result<(), Diagnostic> {
    let Some(exit_state) = loans.masuk.get(cfg.exit.0).and_then(Option::as_ref) else {
        return Ok(()); // an unreachable exit is possible for an infinite loop
    };
    let Some(id) = exit_state.maybe_active.iter().min() else {
        return Ok(());
    };
    let origin = cfg
        .loans
        .get(id.0)
        .map(|loan| loan.origin)
        .unwrap_or_default();
    Err(galat_cfg(
        "VUE-CFG-026",
        format!("loan {} masih aktif saat CFG mencapai ExitBlock", id.0),
        origin,
    ))
}

#[cfg(not(feature = "strict-hir"))]
fn build_cfg(function: &Function) -> Result<ControlFlowGraph, Diagnostic> {
    let mut pembentuk = PembentukCfg::new();
    for parameter in &function.params {
        let id = pembentuk.declare(
            parameter.name.clone(),
            parameter.span,
            parameter.span,
            false,
        )?;
        pembentuk.cfg.parameter_bindings.push(id);
    }
    pembentuk.lower_statements(&function.body)?;
    pembentuk.finish()
}

#[cfg(not(feature = "strict-hir"))]
impl PembentukCfg {
    fn new() -> Self {
        let mut pembentuk = Self {
            cfg: ControlFlowGraph {
                blocks: Vec::new(),
                entry: BasicBlockId(0),
                exit: BasicBlockId(1),
                bindings: Vec::new(),
                parameter_bindings: Vec::new(),
                loans: Vec::new(),
                borrower_loans: HashMap::new(),
            },
            kini: None,
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
        };
        let entry = pembentuk.new_block(None);
        let exit = pembentuk.new_block(None);
        pembentuk.cfg.entry = entry;
        pembentuk.cfg.exit = exit;
        pembentuk.kini = Some(entry);
        pembentuk
    }

    fn new_block(&mut self, join_kind: Option<JoinKind>) -> BasicBlockId {
        let id = BasicBlockId(self.cfg.blocks.len());
        self.cfg.blocks.push(BasicBlock {
            id,
            span: None,
            instructions: Vec::new(),
            terminator: None,
            successors: Vec::new(),
            predecessors: Vec::new(),
            join_kind,
        });
        id
    }

    fn current(&mut self) -> BasicBlockId {
        if let Some(id) = self.kini {
            id
        } else {
            // Statement sesudah return/break/continue tetap terbentuk sebagai block yatim.
            let id = self.new_block(None);
            self.kini = Some(id);
            id
        }
    }

    fn append(&mut self, instruction: Instruction) {
        let block_id = self.current();
        let block = &mut self.cfg.blocks[block_id.0];
        block.span.get_or_insert(instruction.span);
        block.instructions.push(instruction);
    }

    fn terminate(&mut self, terminator: Terminator) -> Result<(), Diagnostic> {
        let id = self.current();
        if self.cfg.blocks[id.0].terminator.is_some() {
            return Err(galat_cfg(
                "VUE-CFG-001",
                "block menerima lebih dari satu terminator",
                terminator.span().unwrap_or_default(),
            ));
        }
        if self.cfg.blocks[id.0].span.is_none() {
            self.cfg.blocks[id.0].span = terminator.span();
        }
        self.cfg.blocks[id.0].terminator = Some(terminator);
        self.kini = None;
        Ok(())
    }

    fn declare(
        &mut self,
        name: String,
        declaration: Span,
        instruction_span: Span,
        emit_instruction: bool,
    ) -> Result<BindingId, Diagnostic> {
        let current_scope = self.scopes.last_mut().expect("scope fungsi tersedia");
        if current_scope.contains_key(&name) {
            return Err(galat_cfg(
                "VUE-SEM-005",
                format!("nama '{name}' dideklarasikan dua kali pada scope yang sama"),
                declaration,
            ));
        }
        let id = BindingId(self.cfg.bindings.len());
        self.cfg.bindings.push(Binding {
            id,
            name: name.clone(),
            declaration,
        });
        current_scope.insert(name, id);
        if emit_instruction {
            self.append(Instruction {
                kind: InstructionKind::Declare(id),
                span: instruction_span,
            });
        }
        Ok(id)
    }

    fn resolve(&self, name: &str, span: Span) -> Result<BindingId, Diagnostic> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
            .ok_or_else(|| {
                galat_cfg(
                    "VUE-SEM-008",
                    format!("nama '{name}' tidak ditemukan saat resolusi binding Perify"),
                    span,
                )
            })
    }

    fn lower_expr(&mut self, expression: &Expr) -> Result<(), Diagnostic> {
        match expression {
            Expr::Name(name, span) => {
                let id = self.resolve(name, *span)?;
                self.append(Instruction {
                    kind: InstructionKind::ReadPlace(id),
                    span: *span,
                });
            }
            Expr::Borrow { span, .. } => {
                return Err(galat_cfg(
                    "VUE-LOAN-002",
                    "borrow harus disimpan ke binding langsung",
                    *span,
                ));
            }
            Expr::Move { value, span } => {
                if let Expr::Name(name, _) = &**value {
                    let id = self.resolve(name, *span)?;
                    self.append(Instruction {
                        kind: InstructionKind::MovePlace(id),
                        span: *span,
                    });
                } else {
                    return Err(galat_cfg(
                        "VUE-PERIFY-003",
                        "vlih saat ini harus memindahkan nama variabel langsung",
                        *span,
                    ));
                }
            }
            Expr::Call(_, args, _) => {
                for arg in args {
                    self.lower_expr(arg)?;
                }
            }
            Expr::Unary { value, .. } => self.lower_expr(value)?,
            Expr::Binary { left, right, .. } => {
                self.lower_expr(left)?;
                self.lower_expr(right)?;
            }
            Expr::Int(..)
            | Expr::Float(..)
            | Expr::Text(..)
            | Expr::Character(..)
            | Expr::Bool(..) => {}
        }
        Ok(())
    }

    fn lower_statements(&mut self, statements: &[Stmt]) -> Result<(), Diagnostic> {
        for statement in statements {
            self.lower_statement(statement)?;
        }
        Ok(())
    }

    fn emit_scope_ends(&mut self, from_depth: usize) {
        let endings: Vec<(LoanId, Span)> = self
            .scopes
            .iter()
            .skip(from_depth)
            .flat_map(|scope| scope.values().copied())
            .filter_map(|borrower| {
                self.cfg
                    .borrower_loans
                    .get(&borrower)
                    .copied()
                    .map(|id| (id, self.cfg.bindings[borrower.0].declaration))
            })
            .collect();
        let mut endings = endings;
        endings.sort_by_key(|(id, _)| std::cmp::Reverse(id.0));
        for (id, span) in endings {
            self.append(Instruction {
                kind: InstructionKind::EndLoan {
                    id,
                    explicit: false,
                },
                span,
            });
        }
    }

    fn lower_scoped(&mut self, statements: &[Stmt]) -> Result<(), Diagnostic> {
        self.scopes.push(HashMap::new());
        let depth = self.scopes.len() - 1;
        let result = self.lower_statements(statements);
        if result.is_ok() && self.kini.is_some() {
            self.emit_scope_ends(depth);
        }
        self.scopes.pop();
        result
    }

    fn lower_statement(&mut self, statement: &Stmt) -> Result<(), Diagnostic> {
        let current = self.current();
        match statement {
            Stmt::Let {
                name, value, span, ..
            } => {
                if let Expr::Borrow {
                    mutable,
                    value,
                    span: borrow_span,
                } = value
                {
                    let Expr::Name(owner_name, _) = &**value else {
                        return Err(galat_cfg(
                            "VUE-LOAN-002",
                            "borrow hanya menerima binding langsung",
                            *borrow_span,
                        ));
                    };
                    let owner = self.resolve(owner_name, *borrow_span)?;
                    let parent = self.cfg.borrower_loans.get(&owner).copied();
                    let borrower = self.declare(name.clone(), *span, *span, true)?;
                    let id = LoanId(self.cfg.loans.len());
                    let kind = if *mutable {
                        BorrowKind::Exclusive
                    } else {
                        BorrowKind::Shared
                    };
                    let place = parent
                        .map(|parent_id| self.cfg.loans[parent_id.0].place.clone())
                        .unwrap_or(Place {
                            binding: owner,
                            projections: Vec::new(),
                        });
                    if let Some(parent_id) = parent {
                        let parent_loan = &self.cfg.loans[parent_id.0];
                        if parent_loan.kind == BorrowKind::Shared && kind == BorrowKind::Exclusive {
                            return Err(galat_cfg(
                                "VUE-LOAN-018",
                                "peminjaman eksklusif tidak dapat dibuat dari peminjam bersama",
                                *borrow_span,
                            ));
                        }
                    }
                    self.cfg.loans.push(Loan {
                        id,
                        owner,
                        borrower,
                        place,
                        kind,
                        origin: *borrow_span,
                        parent,
                        state: LoanState::Active,
                    });
                    self.cfg.borrower_loans.insert(borrower, id);
                    self.append(Instruction {
                        kind: if parent.is_some() {
                            InstructionKind::ReborrowPlace(id)
                        } else if *mutable {
                            InstructionKind::CreateExclusiveLoan(id)
                        } else {
                            InstructionKind::CreateSharedLoan(id)
                        },
                        span: *borrow_span,
                    });
                } else {
                    self.lower_expr(value)?;
                    self.declare(name.clone(), *span, *span, true)?;
                }
            }
            Stmt::EndBorrow { name, span } => {
                let borrower = self.resolve(name, *span)?;
                let Some(id) = self.cfg.borrower_loans.get(&borrower).copied() else {
                    return Err(galat_cfg(
                        "VUE-LOAN-003",
                        format!("'{name}' bukan borrower"),
                        *span,
                    ));
                };
                self.append(Instruction {
                    kind: InstructionKind::EndLoan { id, explicit: true },
                    span: *span,
                });
            }
            Stmt::Assign { name, value, span } => {
                self.lower_expr(value)?;
                let id = self.resolve(name, *span)?;
                self.append(Instruction {
                    kind: InstructionKind::WritePlace(id),
                    span: *span,
                });
            }
            Stmt::Print(expression, _)
            | Stmt::PrintErr(expression, _)
            | Stmt::Expr(expression, _) => {
                self.lower_expr(expression)?;
            }
            Stmt::LibraryCall { args, .. } => {
                for arg in args {
                    self.lower_expr(arg)?;
                }
            }
            Stmt::Return(value, span) => {
                if let Some(value) = value {
                    self.lower_expr(value)?;
                }
                self.emit_scope_ends(0);
                self.terminate(Terminator::Return {
                    target: self.cfg.exit,
                    span: *span,
                })?;
            }
            Stmt::If {
                cond,
                yes,
                no,
                span,
            } => {
                self.lower_expr(cond)?;
                let then_block = self.new_block(None);
                let else_block = self.new_block(None);
                let merge_block = self.new_block(Some(JoinKind::Branch));
                self.cfg.blocks[current.0].terminator = Some(Terminator::Branch {
                    then_block,
                    else_block,
                    span: *span,
                });
                self.kini = Some(then_block);
                self.lower_scoped(yes)?;
                if self.kini.is_some() {
                    self.terminate(Terminator::Goto {
                        target: merge_block,
                        span: Some(*span),
                    })?;
                }
                self.kini = Some(else_block);
                self.lower_scoped(no)?;
                if self.kini.is_some() {
                    self.terminate(Terminator::Goto {
                        target: merge_block,
                        span: Some(*span),
                    })?;
                }
                self.kini = Some(merge_block);
            }
            Stmt::While { cond, body, span } => {
                let header = self.new_block(Some(JoinKind::LoopHeader));
                let body_block = self.new_block(None);
                let loop_exit = self.new_block(Some(JoinKind::LoopExit));
                self.terminate(Terminator::Goto {
                    target: header,
                    span: Some(*span),
                })?;
                self.kini = Some(header);
                self.lower_expr(cond)?;
                self.terminate(Terminator::Branch {
                    then_block: body_block,
                    else_block: loop_exit,
                    span: *span,
                })?;
                self.loops.push(KonteksLoop {
                    header,
                    keluar: loop_exit,
                    scope_depth: self.scopes.len(),
                });
                self.kini = Some(body_block);
                self.lower_scoped(body)?;
                if self.kini.is_some() {
                    self.terminate(Terminator::Goto {
                        target: header,
                        span: Some(*span),
                    })?;
                }
                self.loops.pop();
                self.kini = Some(loop_exit);
            }
            Stmt::Break(span) => {
                let Some(loop_context) = self.loops.last().copied() else {
                    return Err(galat_cfg("VUE-CFG-002", "hentikan tanpa loop aktif", *span));
                };
                self.emit_scope_ends(loop_context.scope_depth);
                self.terminate(Terminator::Goto {
                    target: loop_context.keluar,
                    span: Some(*span),
                })?;
            }
            Stmt::Continue(span) => {
                let Some(loop_context) = self.loops.last().copied() else {
                    return Err(galat_cfg(
                        "VUE-CFG-003",
                        "lanjutkan tanpa loop aktif",
                        *span,
                    ));
                };
                self.emit_scope_ends(loop_context.scope_depth);
                self.terminate(Terminator::Goto {
                    target: loop_context.header,
                    span: Some(*span),
                })?;
            }
        }
        let _ = current;
        Ok(())
    }

    fn finish(mut self) -> Result<ControlFlowGraph, Diagnostic> {
        if self.kini.is_some() {
            self.emit_scope_ends(0);
            self.terminate(Terminator::Goto {
                target: self.cfg.exit,
                span: None,
            })?;
        }
        self.cfg.blocks[self.cfg.exit.0].terminator = Some(Terminator::Exit);
        refresh_edges(&mut self.cfg);
        Ok(self.cfg)
    }
}

fn refresh_edges(cfg: &mut ControlFlowGraph) {
    for block in &mut cfg.blocks {
        block.successors = block
            .terminator
            .as_ref()
            .map(Terminator::successors)
            .unwrap_or_default();
        block.predecessors.clear();
    }
    let edges: Vec<(BasicBlockId, BasicBlockId)> = cfg
        .blocks
        .iter()
        .flat_map(|block| {
            block
                .successors
                .iter()
                .copied()
                .map(move |target| (block.id, target))
        })
        .collect();
    for (from, to) in edges {
        if let Some(target) = cfg.blocks.get_mut(to.0) {
            target.predecessors.push(from);
        }
    }
    for block in &mut cfg.blocks {
        block.predecessors.sort_unstable();
    }
}

fn verify_cfg(cfg: &ControlFlowGraph) -> Result<(), Diagnostic> {
    if cfg.entry == cfg.exit || cfg.entry.0 >= cfg.blocks.len() || cfg.exit.0 >= cfg.blocks.len() {
        return Err(galat_cfg(
            "VUE-CFG-010",
            "identitas entry/exit block tidak valid",
            Span::default(),
        ));
    }
    for (index, binding) in cfg.bindings.iter().enumerate() {
        if binding.id.0 != index {
            return Err(galat_cfg(
                "VUE-CFG-019",
                "BindingId tidak sesuai posisi dalam tabel binding",
                binding.declaration,
            ));
        }
    }
    for (index, loan) in cfg.loans.iter().enumerate() {
        if loan.id.0 != index
            || loan.owner.0 >= cfg.bindings.len()
            || loan.borrower.0 >= cfg.bindings.len()
            || loan.parent.is_some_and(|parent| parent.0 >= index)
            || cfg.borrower_loans.get(&loan.borrower) != Some(&loan.id)
        {
            return Err(galat_cfg(
                "VUE-CFG-024",
                "identitas atau relasi loan CFG tidak konsisten",
                loan.origin,
            ));
        }
    }
    let mut expected_predecessors = vec![Vec::new(); cfg.blocks.len()];
    for (index, block) in cfg.blocks.iter().enumerate() {
        if block.id.0 != index {
            return Err(galat_cfg(
                "VUE-CFG-011",
                "nomor block tidak sesuai posisi dalam CFG",
                block.span.unwrap_or_default(),
            ));
        }
        let Some(terminator) = &block.terminator else {
            return Err(galat_cfg(
                "VUE-CFG-012",
                "basic block tidak memiliki terminator",
                block.span.unwrap_or_default(),
            ));
        };
        if (block.id == cfg.exit) != matches!(terminator, Terminator::Exit) {
            return Err(galat_cfg(
                "VUE-CFG-013",
                "terminator exit hanya boleh ada pada ExitBlock",
                block.span.unwrap_or_default(),
            ));
        }
        if let Terminator::Return { target, span } = terminator
            && *target != cfg.exit
        {
            return Err(galat_cfg(
                "VUE-CFG-020",
                "terminator return harus menuju ExitBlock, bukan block normal",
                *span,
            ));
        }
        for instruction in &block.instructions {
            let loan_id = match instruction.kind {
                InstructionKind::CreateSharedLoan(id)
                | InstructionKind::CreateExclusiveLoan(id)
                | InstructionKind::ReborrowPlace(id)
                | InstructionKind::EndLoan { id, .. } => Some(id),
                _ => None,
            };
            if loan_id.is_some_and(|id| id.0 >= cfg.loans.len()) {
                return Err(galat_cfg(
                    "VUE-CFG-025",
                    "event CFG menunjuk LoanId yang tidak valid",
                    instruction.span,
                ));
            }
        }
        let term_successors = terminator.successors();
        if term_successors != block.successors {
            return Err(galat_cfg(
                "VUE-CFG-014",
                "daftar successor tidak cocok dengan terminator block",
                terminator.span().unwrap_or_default(),
            ));
        }
        let mut seen = HashSet::new();
        for target in &block.successors {
            if target.0 >= cfg.blocks.len() {
                return Err(galat_cfg(
                    "VUE-CFG-015",
                    format!("edge menunjuk block tidak ada: {}", target.0),
                    terminator.span().unwrap_or_default(),
                ));
            }
            if !seen.insert(*target) {
                return Err(galat_cfg(
                    "VUE-CFG-016",
                    "successor ganda pada satu block",
                    terminator.span().unwrap_or_default(),
                ));
            }
            expected_predecessors[target.0].push(block.id);
        }
    }
    if !cfg.blocks[cfg.entry.0].predecessors.is_empty() {
        return Err(galat_cfg(
            "VUE-CFG-017",
            "EntryBlock tidak boleh mempunyai predecessor",
            cfg.blocks[cfg.entry.0].span.unwrap_or_default(),
        ));
    }
    for (index, block) in cfg.blocks.iter().enumerate() {
        expected_predecessors[index].sort_unstable();
        if block.predecessors != expected_predecessors[index] {
            return Err(galat_cfg(
                "VUE-CFG-018",
                format!(
                    "predecessor block {} tidak konsisten dengan edge",
                    block.id.0
                ),
                block.span.unwrap_or_default(),
            ));
        }
    }
    Ok(())
}

fn reachable_blocks(cfg: &ControlFlowGraph) -> HashSet<BasicBlockId> {
    let mut reachable = HashSet::new();
    let mut pending = VecDeque::from([cfg.entry]);
    while let Some(id) = pending.pop_front() {
        if !reachable.insert(id) {
            continue;
        }
        pending.extend(cfg.blocks[id.0].successors.iter().copied());
    }
    reachable
}

fn span_key(span: Span) -> (usize, usize, usize) {
    (span.mulai, span.baris, span.kolom)
}

fn join_status(
    left: StatusPindah,
    right: StatusPindah,
    join_kind: Option<JoinKind>,
) -> StatusPindah {
    use StatusPindah::{Dipindah, Hidup, MungkinDipindah};
    if left == right {
        return left;
    }
    match (left, right) {
        (Hidup, Hidup) => Hidup,
        (Dipindah(a), Dipindah(b)) => Dipindah(if span_key(a) <= span_key(b) { a } else { b }),
        (Hidup, Dipindah(at)) | (Dipindah(at), Hidup) => MungkinDipindah {
            pada: at,
            melalui: join_kind.unwrap_or(JoinKind::General),
        },
        (
            MungkinDipindah {
                pada: a,
                melalui: ka,
            },
            MungkinDipindah {
                pada: b,
                melalui: kb,
            },
        ) => {
            if (span_key(a), ka as u8) <= (span_key(b), kb as u8) {
                MungkinDipindah {
                    pada: a,
                    melalui: ka,
                }
            } else {
                MungkinDipindah {
                    pada: b,
                    melalui: kb,
                }
            }
        }
        (MungkinDipindah { pada, melalui }, Hidup | Dipindah(_))
        | (Hidup | Dipindah(_), MungkinDipindah { pada, melalui }) => {
            MungkinDipindah { pada, melalui }
        }
    }
}

fn join_predecessors(
    cfg: &ControlFlowGraph,
    block: BasicBlockId,
    keluar: &[Option<StatusBlock>],
) -> Option<StatusBlock> {
    let sources: Vec<&StatusBlock> = cfg.blocks[block.0]
        .predecessors
        .iter()
        .filter_map(|pred| keluar[pred.0].as_ref())
        .collect();
    if sources.is_empty() {
        return None;
    }
    let mut merged = StatusBlock::new();
    for source in sources {
        for (id, state) in source {
            merged
                .entry(*id)
                .and_modify(|prior| {
                    *prior = join_status(*prior, *state, cfg.blocks[block.0].join_kind)
                })
                .or_insert(*state);
        }
    }
    Some(merged)
}

fn transfer_block(block: &BasicBlock, input: &StatusBlock) -> StatusBlock {
    let mut state = input.clone();
    for instruction in &block.instructions {
        match instruction.kind {
            InstructionKind::Declare(id) => {
                state.insert(id, StatusPindah::Hidup);
            }
            InstructionKind::MovePlace(id) => {
                if matches!(state.get(&id), Some(StatusPindah::Hidup)) {
                    state.insert(id, StatusPindah::Dipindah(instruction.span));
                }
            }
            InstructionKind::ReadPlace(_)
            | InstructionKind::WritePlace(_)
            | InstructionKind::CreateSharedLoan(_)
            | InstructionKind::CreateExclusiveLoan(_)
            | InstructionKind::ReborrowPlace(_)
            | InstructionKind::EndLoan { .. } => {}
        }
    }
    state
}

fn solve_fixed_point(cfg: &ControlFlowGraph, reachable: &HashSet<BasicBlockId>) -> HasilAnalisis {
    let mut masuk = vec![None; cfg.blocks.len()];
    let mut keluar = vec![None; cfg.blocks.len()];
    let mut initial = StatusBlock::new();
    for id in &cfg.parameter_bindings {
        initial.insert(*id, StatusPindah::Hidup);
    }
    masuk[cfg.entry.0] = Some(initial);
    let mut pending = VecDeque::from([cfg.entry]);
    let mut queued = vec![false; cfg.blocks.len()];
    queued[cfg.entry.0] = true;
    while let Some(id) = pending.pop_front() {
        queued[id.0] = false;
        if !reachable.contains(&id) {
            continue;
        }
        let Some(input) = masuk[id.0].as_ref() else {
            continue;
        };
        let output = transfer_block(&cfg.blocks[id.0], input);
        if keluar[id.0].as_ref() == Some(&output) {
            continue;
        }
        keluar[id.0] = Some(output);
        for successor in &cfg.blocks[id.0].successors {
            if *successor != cfg.entry && reachable.contains(successor) {
                let new_input = join_predecessors(cfg, *successor, &keluar);
                if masuk[successor.0] != new_input {
                    masuk[successor.0] = new_input;
                    if !queued[successor.0] {
                        pending.push_back(*successor);
                        queued[successor.0] = true;
                    }
                }
            }
        }
    }
    HasilAnalisis { masuk, keluar }
}

type LoanSet = std::collections::BTreeSet<LoanId>;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LoanFlow {
    maybe_active: LoanSet,
    definitely_active: LoanSet,
}

fn join_loan_flows<'a>(states: impl IntoIterator<Item = &'a LoanFlow>) -> Option<LoanFlow> {
    let mut states = states.into_iter();
    let first = states.next()?;
    let mut joined = first.clone();
    for state in states {
        joined
            .maybe_active
            .extend(state.maybe_active.iter().copied());
        joined
            .definitely_active
            .retain(|loan| state.definitely_active.contains(loan));
    }
    Some(joined)
}

fn transfer_loan_block(block: &BasicBlock, input: &LoanFlow) -> LoanFlow {
    let mut state = input.clone();
    for instruction in &block.instructions {
        match instruction.kind {
            InstructionKind::CreateSharedLoan(id)
            | InstructionKind::CreateExclusiveLoan(id)
            | InstructionKind::ReborrowPlace(id) => {
                state.maybe_active.insert(id);
                state.definitely_active.insert(id);
            }
            InstructionKind::EndLoan { id, .. } => {
                state.maybe_active.remove(&id);
                state.definitely_active.remove(&id);
            }
            _ => {}
        }
    }
    state
}

struct HasilLoan {
    masuk: Vec<Option<LoanFlow>>,
    keluar: Vec<Option<LoanFlow>>,
}

fn solve_loan_flow(cfg: &ControlFlowGraph, reachable: &HashSet<BasicBlockId>) -> HasilLoan {
    let mut incoming: Vec<Option<LoanFlow>> = vec![None; cfg.blocks.len()];
    let mut outgoing: Vec<Option<LoanFlow>> = vec![None; cfg.blocks.len()];
    incoming[cfg.entry.0] = Some(LoanFlow::default());
    let mut pending = VecDeque::from([cfg.entry]);
    let mut queued = vec![false; cfg.blocks.len()];
    queued[cfg.entry.0] = true;
    while let Some(id) = pending.pop_front() {
        queued[id.0] = false;
        if !reachable.contains(&id) {
            continue;
        }
        if id != cfg.entry {
            let predecessors: Vec<&LoanFlow> = cfg.blocks[id.0]
                .predecessors
                .iter()
                .filter_map(|pred| outgoing[pred.0].as_ref())
                .collect();
            let new_input = join_loan_flows(predecessors);
            if incoming[id.0] != new_input {
                incoming[id.0] = new_input;
            }
        }
        let Some(input) = incoming[id.0].as_ref() else {
            continue;
        };
        let output = transfer_loan_block(&cfg.blocks[id.0], input);
        if outgoing[id.0].as_ref() == Some(&output) {
            continue;
        }
        outgoing[id.0] = Some(output);
        for succ in &cfg.blocks[id.0].successors {
            if reachable.contains(succ) && !queued[succ.0] {
                pending.push_back(*succ);
                queued[succ.0] = true;
            }
        }
    }
    HasilLoan {
        masuk: incoming,
        keluar: outgoing,
    }
}

fn verify_loan_flow(
    cfg: &ControlFlowGraph,
    reachable: &HashSet<BasicBlockId>,
    result: &HasilLoan,
) -> Result<(), Diagnostic> {
    for block in &cfg.blocks {
        if !reachable.contains(&block.id) {
            continue;
        }
        let Some(input) = result.masuk[block.id.0].as_ref() else {
            return Err(galat_cfg(
                "VUE-PFY-030",
                "block reachable tidak memiliki loan state masuk",
                block.span.unwrap_or_default(),
            ));
        };
        let Some(output) = result.keluar[block.id.0].as_ref() else {
            return Err(galat_cfg(
                "VUE-PFY-031",
                "block reachable tidak memiliki loan state keluar",
                block.span.unwrap_or_default(),
            ));
        };
        if transfer_loan_block(block, input) != *output {
            return Err(galat_cfg(
                "VUE-PFY-032",
                "loan transfer tidak konsisten setelah fixed point",
                block.span.unwrap_or_default(),
            ));
        }
        for successor in &block.successors {
            if !reachable.contains(successor) || *successor == cfg.entry {
                continue;
            }
            let preds: Vec<&LoanFlow> = cfg.blocks[successor.0]
                .predecessors
                .iter()
                .filter_map(|pred| result.keluar[pred.0].as_ref())
                .collect();
            if preds.is_empty() {
                continue;
            }
            let expected = join_loan_flows(preds).expect("predecessor loan states exist");
            if result.masuk[successor.0].as_ref() != Some(&expected) {
                return Err(galat_cfg(
                    "VUE-PFY-033",
                    "loan join predecessor belum mencapai fixed point",
                    cfg.blocks[successor.0].span.unwrap_or_default(),
                ));
            }
        }
    }
    Ok(())
}

fn is_loan_ancestor(cfg: &ControlFlowGraph, ancestor: LoanId, loan: &Loan) -> bool {
    let mut parent = loan.parent;
    while let Some(id) = parent {
        if id == ancestor {
            return true;
        }
        parent = cfg.loans[id.0].parent;
    }
    false
}

fn diagnostics_loans(cfg: &ControlFlowGraph, incoming: &[Option<LoanFlow>]) -> Vec<Diagnostic> {
    let facts = LayoutFacts::default();
    let mut errors = Vec::new();
    let mut ordered: Vec<&BasicBlock> = cfg.blocks.iter().collect();
    ordered.sort_by_key(|block| block.id);
    for block in ordered {
        let Some(input) = incoming[block.id.0].as_ref() else {
            continue;
        };
        let mut active = input.maybe_active.clone();
        let mut definite = input.definitely_active.clone();
        for instruction in &block.instructions {
            let mut report =
                |code, message: String| errors.push(galat_perify(code, message, instruction.span));
            match instruction.kind {
                InstructionKind::CreateSharedLoan(id)
                | InstructionKind::CreateExclusiveLoan(id)
                | InstructionKind::ReborrowPlace(id) => {
                    let loan = &cfg.loans[id.0];
                    if let Some(parent_id) = loan.parent {
                        let parent = &cfg.loans[parent_id.0];
                        let parent_suspended = active.iter().any(|child_id| {
                            let child = &cfg.loans[child_id.0];
                            child.parent == Some(parent_id)
                                && (loan.kind == BorrowKind::Exclusive
                                    || child.kind == BorrowKind::Exclusive)
                        });
                        if !definite.contains(&parent_id) || parent_suspended {
                            report(
                                "VUE-LOAN-021",
                                format!(
                                    "reborrow ditolak karena parent tidak aktif pasti atau sedang ditangguhkan; parent dibuat di {}:{}",
                                    parent.origin.baris, parent.origin.kolom
                                ),
                            );
                        }
                    }
                    for active_id in &active {
                        let prior = &cfg.loans[active_id.0];
                        if is_loan_ancestor(cfg, *active_id, loan)
                            || matches!(
                                overlap(&loan.place, &prior.place, &facts),
                                Overlap::Disjoint
                            )
                        {
                            continue;
                        }
                        if loan.kind == BorrowKind::Exclusive || prior.kind == BorrowKind::Exclusive
                        {
                            report(
                                "VUE-LOAN-010",
                                format!(
                                    "peminjaman {:?} konflik dengan peminjaman {:?}; lokasi {:?} bertabrakan. Peminjaman pertama di {}:{}, peminjaman kedua di {}:{}",
                                    loan.kind,
                                    prior.kind,
                                    overlap(&loan.place, &prior.place, &facts),
                                    prior.origin.baris,
                                    prior.origin.kolom,
                                    loan.origin.baris,
                                    loan.origin.kolom
                                ),
                            );
                            break;
                        }
                    }
                    active.insert(id);
                    definite.insert(id);
                }
                InstructionKind::EndLoan { id, explicit } => {
                    let has_active_child = active
                        .iter()
                        .any(|child_id| cfg.loans[child_id.0].parent == Some(id));
                    let was_definite = definite.remove(&id);
                    if explicit && has_active_child {
                        let loan = &cfg.loans[id.0];
                        report(
                            "VUE-LOAN-019",
                            format!(
                                "vakh induk ditolak karena peminjaman turunan masih aktif; peminjaman induk dibuat di {}:{}",
                                loan.origin.baris, loan.origin.kolom
                            ),
                        );
                    }
                    if explicit && !was_definite {
                        let loan = &cfg.loans[id.0];
                        report(
                            "VUE-LOAN-011",
                            format!(
                                "vakh pada peminjam yang tidak aktif di jalur ini; peminjaman {:?} dibuat di {}:{}",
                                loan.kind, loan.origin.baris, loan.origin.kolom
                            ),
                        );
                    }
                    active.remove(&id);
                    definite.remove(&id);
                }
                InstructionKind::ReadPlace(binding)
                | InstructionKind::WritePlace(binding)
                | InstructionKind::MovePlace(binding) => {
                    let borrower_loan = cfg.borrower_loans.get(&binding).copied();
                    if let Some(id) = borrower_loan {
                        let loan = &cfg.loans[id.0];
                        if !definite.contains(&id) {
                            report(
                                "VUE-LOAN-012",
                                format!(
                                    "penggunaan borrower setelah loan berakhir atau tidak aktif; loan dibuat di {}:{}",
                                    loan.origin.baris, loan.origin.kolom
                                ),
                            );
                        } else if active.iter().any(|child| {
                            let child_loan = &cfg.loans[child.0];
                            child_loan.parent == Some(id)
                                && (loan.kind == BorrowKind::Exclusive
                                    || child_loan.kind == BorrowKind::Exclusive)
                        }) {
                            report(
                                "VUE-LOAN-020",
                                format!(
                                    "parent loan sedang ditangguhkan oleh child; parent dibuat di {}:{}",
                                    loan.origin.baris, loan.origin.kolom
                                ),
                            );
                        } else if matches!(instruction.kind, InstructionKind::WritePlace(_))
                            && loan.kind != BorrowKind::Exclusive
                        {
                            report(
                                "VUE-LOAN-013",
                                format!(
                                    "write melalui shared loan ditolak; loan dibuat di {}:{}",
                                    loan.origin.baris, loan.origin.kolom
                                ),
                            );
                        } else if matches!(instruction.kind, InstructionKind::MovePlace(_)) {
                            report(
                                "VUE-LOAN-014",
                                format!(
                                    "memindahkan borrower aktif ditolak; loan dibuat di {}:{}",
                                    loan.origin.baris, loan.origin.kolom
                                ),
                            );
                        }
                    } else {
                        let place = Place {
                            binding,
                            projections: Vec::new(),
                        };
                        for id in &active {
                            let loan = &cfg.loans[id.0];
                            if matches!(overlap(&place, &loan.place, &facts), Overlap::Disjoint) {
                                continue;
                            }
                            let conflict = match instruction.kind {
                                InstructionKind::ReadPlace(_) => loan.kind == BorrowKind::Exclusive,
                                InstructionKind::WritePlace(_) | InstructionKind::MovePlace(_) => {
                                    true
                                }
                                _ => false,
                            };
                            if conflict {
                                let action = match instruction.kind {
                                    InstructionKind::ReadPlace(_) => "read",
                                    InstructionKind::WritePlace(_) => "write",
                                    _ => "move",
                                };
                                report(
                                    "VUE-LOAN-015",
                                    format!(
                                        "{action} owner konflik dengan {:?} loan pada place {:?}; borrow di {}:{}, akses di {}:{}",
                                        loan.kind,
                                        overlap(&place, &loan.place, &facts),
                                        loan.origin.baris,
                                        loan.origin.kolom,
                                        instruction.span.baris,
                                        instruction.span.kolom
                                    ),
                                );
                                break;
                            }
                        }
                    }
                }
                InstructionKind::Declare(_) => {}
            }
        }
        if matches!(block.terminator, Some(Terminator::Return { .. })) && !active.is_empty() {
            let id = *active.iter().next().unwrap();
            let loan = &cfg.loans[id.0];
            let span = block
                .terminator
                .as_ref()
                .and_then(Terminator::span)
                .unwrap_or_default();
            errors.push(galat_perify(
                "VUE-LOAN-016",
                format!(
                    "return saat {:?} loan masih aktif; borrow dibuat di {}:{}",
                    loan.kind, loan.origin.baris, loan.origin.kolom
                ),
                span,
            ));
        }
    }
    errors.sort_by_key(|error| (error.baris, error.kolom, error.kode));
    errors
}

fn verify_dataflow(
    cfg: &ControlFlowGraph,
    reachable: &HashSet<BasicBlockId>,
    result: &HasilAnalisis,
) -> Result<(), Diagnostic> {
    for block in &cfg.blocks {
        let id = block.id;
        if !reachable.contains(&id) {
            continue;
        }
        let Some(input) = result.masuk[id.0].as_ref() else {
            return Err(galat_cfg(
                "VUE-PFY-020",
                "block terjangkau tidak memperoleh state masuk dari solver",
                cfg.blocks[id.0].span.unwrap_or_default(),
            ));
        };
        let Some(output) = result.keluar[id.0].as_ref() else {
            return Err(galat_cfg(
                "VUE-PFY-021",
                "block terjangkau tidak memperoleh state keluar dari solver",
                cfg.blocks[id.0].span.unwrap_or_default(),
            ));
        };
        if transfer_block(&cfg.blocks[id.0], input) != *output {
            return Err(galat_cfg(
                "VUE-PFY-022",
                "state keluar tidak cocok dengan transfer function block",
                cfg.blocks[id.0].span.unwrap_or_default(),
            ));
        }
        for successor in &cfg.blocks[id.0].successors {
            if *successor == cfg.entry || !reachable.contains(successor) {
                continue;
            }
            let expected = join_predecessors(cfg, *successor, &result.keluar);
            if result.masuk[successor.0] != expected {
                return Err(galat_cfg(
                    "VUE-PFY-023",
                    "state masuk successor belum mencapai fixed point",
                    cfg.blocks[successor.0].span.unwrap_or_default(),
                ));
            }
        }
    }
    Ok(())
}

fn diagnostics_at_fixed_point(cfg: &ControlFlowGraph, result: &HasilAnalisis) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    for block in &cfg.blocks {
        let Some(input) = result.masuk[block.id.0].as_ref() else {
            continue;
        };
        let mut state = input.clone();
        for instruction in &block.instructions {
            match instruction.kind {
                InstructionKind::Declare(id) => {
                    state.insert(id, StatusPindah::Hidup);
                }
                InstructionKind::ReadPlace(id)
                | InstructionKind::MovePlace(id)
                | InstructionKind::WritePlace(id) => match state.get(&id).copied() {
                    Some(StatusPindah::Hidup) => {
                        if matches!(instruction.kind, InstructionKind::MovePlace(_)) {
                            state.insert(id, StatusPindah::Dipindah(instruction.span));
                        }
                    }
                    Some(status) => {
                        errors.push(diagnostic_for_status(cfg, id, status, instruction.span))
                    }
                    None => errors.push(galat_perify(
                        "VUE-PERIFY-004",
                        format!(
                            "nilai '{}' belum terinisialisasi pada jalur ini",
                            cfg.bindings[id.0].name
                        ),
                        instruction.span,
                    )),
                },
                InstructionKind::CreateSharedLoan(id)
                | InstructionKind::CreateExclusiveLoan(id)
                | InstructionKind::ReborrowPlace(id) => {
                    let Some(loan) = cfg.loans.get(id.0) else {
                        errors.push(galat_cfg(
                            "VUE-CFG-024",
                            format!("LoanId {} tidak terdaftar saat memeriksa pemilik", id.0),
                            instruction.span,
                        ));
                        continue;
                    };
                    match state.get(&loan.owner).copied() {
                        Some(StatusPindah::Hidup) => {}
                        Some(status) => errors.push(diagnostic_for_status(
                            cfg,
                            loan.owner,
                            status,
                            instruction.span,
                        )),
                        None => errors.push(galat_perify(
                            "VUE-PERIFY-004",
                            format!(
                                "nilai '{}' belum terinisialisasi pada jalur ini",
                                cfg.bindings[loan.owner.0].name
                            ),
                            instruction.span,
                        )),
                    }
                }
                InstructionKind::EndLoan { .. } => {}
            }
        }
    }
    errors.sort_by_key(|error| (error.baris, error.kolom, error.kode));
    errors
}

fn diagnostic_for_status(
    cfg: &ControlFlowGraph,
    id: BindingId,
    status: StatusPindah,
    use_span: Span,
) -> Diagnostic {
    let binding = &cfg.bindings[id.0];
    debug_assert_eq!(binding.id, id);
    let pesan = match status {
        StatusPindah::Hidup => unreachable!(),
        StatusPindah::Dipindah(at) => format!(
            "nilai '{}' sudah dipindahkan; deklarasi di {}:{}, perpindahan di {}:{}",
            binding.name, binding.declaration.baris, binding.declaration.kolom, at.baris, at.kolom
        ),
        StatusPindah::MungkinDipindah { pada, melalui } => {
            let konteks = match melalui {
                JoinKind::Branch => "penggabungan cabang",
                JoinKind::LoopHeader | JoinKind::LoopExit => "analisis perulangan",
                JoinKind::General => "penggabungan jalur kontrol",
            };
            format!(
                "nilai '{}' mungkin sudah dipindahkan pada sebagian jalur ({konteks}); deklarasi di {}:{}, perpindahan di {}:{}",
                binding.name,
                binding.declaration.baris,
                binding.declaration.kolom,
                pada.baris,
                pada.kolom
            )
        }
    };
    galat_perify("VUE-PERIFY-001", pesan, use_span)
}

fn galat_cfg(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
    Diagnostic {
        kode: code,
        pesan: message.into(),
        baris: span.baris,
        kolom: span.kolom,
    }
}

fn galat_perify(code: &'static str, message: impl Into<String>, span: Span) -> Diagnostic {
    galat_cfg(code, message, span)
}

#[cfg(all(test, not(feature = "strict-hir")))]
mod tests {
    use super::*;
    use vie_syntax::parse;

    fn function(source: &str) -> Function {
        parse(source)
            .unwrap()
            .functions
            .into_iter()
            .find(|function| function.name == "utama")
            .expect("fungsi utama ada")
    }

    fn cfg(source: &str) -> ControlFlowGraph {
        build_cfg(&function(source)).unwrap()
    }

    fn span(mulai: usize) -> Span {
        Span {
            mulai,
            akhir: mulai + 1,
            baris: 1,
            kolom: mulai + 1,
        }
    }

    #[test]
    fn normal_function_exit_cleans_root_scope_in_ast_and_hir_cfgs() {
        let source =
            "fungsi utama() hasil void { buat owner = 1; buat loan = vpin owner; vout(loan) }";
        let program = parse(source).unwrap();
        let ast_function = program.functions[0].clone();
        let ast_cfg = build_cfg(&ast_function).unwrap();
        let ir = crate::compile(&program).unwrap();
        let hir_cfg = hir::build_cfg(&ir.hir.functions[0]).unwrap();
        let has_exit_cleanup = |cfg: &ControlFlowGraph| {
            cfg.blocks
                .iter()
                .filter(|block| block.successors.contains(&cfg.exit))
                .any(|block| {
                    block.instructions.iter().any(|instruction| {
                        matches!(
                            instruction.kind,
                            InstructionKind::EndLoan {
                                id: LoanId(0),
                                explicit: false
                            }
                        )
                    })
                })
        };
        assert!(
            has_exit_cleanup(&ast_cfg),
            "AST root scope must end its loan"
        );
        assert!(
            has_exit_cleanup(&hir_cfg),
            "HIR root scope must end its loan"
        );
        let (ast, hir) = compare_ast_hir(&ast_function, &ir.hir.functions[0]);
        assert!(ast.accepted && hir.accepted);
        assert_eq!(ast.trace, hir.trace);
        assert!(run_cfg(ast_cfg.clone()).is_ok());
        assert!(run_cfg(hir_cfg).is_ok());
        let mut leaked = ast_cfg;
        for block in &mut leaked.blocks {
            block.instructions.retain(|instruction| {
                !matches!(
                    instruction.kind,
                    InstructionKind::EndLoan {
                        explicit: false,
                        ..
                    }
                )
            });
        }
        assert_eq!(run_cfg(leaked).unwrap_err().kode, "VUE-CFG-026");
    }

    #[test]
    fn join_state_mencakup_semua_pasangan_wajib() {
        let a = span(1);
        let b = span(2);
        let branch = Some(JoinKind::Branch);
        use StatusPindah::{Dipindah as M, Hidup as A, MungkinDipindah as MM};
        assert_eq!(join_status(A, A, branch), A);
        assert_eq!(join_status(M(a), M(b), branch), M(a));
        assert_eq!(
            join_status(A, M(a), branch),
            MM {
                pada: a,
                melalui: JoinKind::Branch
            }
        );
        assert_eq!(
            join_status(
                MM {
                    pada: a,
                    melalui: JoinKind::Branch
                },
                A,
                branch
            ),
            MM {
                pada: a,
                melalui: JoinKind::Branch
            }
        );
        assert_eq!(
            join_status(
                MM {
                    pada: a,
                    melalui: JoinKind::Branch
                },
                M(b),
                branch
            ),
            MM {
                pada: a,
                melalui: JoinKind::Branch
            }
        );
    }

    #[test]
    fn transfer_deklarasi_dan_move_memperbarui_state() {
        let id = BindingId(0);
        let block = BasicBlock {
            id: BasicBlockId(0),
            span: None,
            instructions: vec![
                Instruction {
                    kind: InstructionKind::Declare(id),
                    span: span(1),
                },
                Instruction {
                    kind: InstructionKind::MovePlace(id),
                    span: span(2),
                },
            ],
            terminator: Some(Terminator::Exit),
            successors: Vec::new(),
            predecessors: Vec::new(),
            join_kind: None,
        };
        let result = transfer_block(&block, &StatusBlock::new());
        assert_eq!(result.get(&id), Some(&StatusPindah::Dipindah(span(2))));
    }

    #[test]
    fn verifier_menerima_graph_dan_menolak_block_tanpa_terminator() {
        let source = "fungsi utama() hasil void { jika benar { vout(1) } jika tidak { vout(2) } }";
        let mut graph = cfg(source);
        verify_cfg(&graph).unwrap();
        let block = graph
            .blocks
            .iter_mut()
            .find(|block| block.id != graph.exit)
            .unwrap();
        block.terminator = None;
        refresh_edges(&mut graph);
        assert_eq!(verify_cfg(&graph).unwrap_err().kode, "VUE-CFG-012");
    }

    #[test]
    fn verifier_menolak_target_edge_tidak_valid() {
        let mut graph = cfg("fungsi utama() hasil void { vout(1) }");
        let entry = graph.entry;
        graph.blocks[entry.0].terminator = Some(Terminator::Goto {
            target: BasicBlockId(usize::MAX),
            span: None,
        });
        graph.blocks[entry.0].successors = vec![BasicBlockId(usize::MAX)];
        assert_eq!(verify_cfg(&graph).unwrap_err().kode, "VUE-CFG-015");
    }

    #[test]
    fn verifier_memastikan_return_mengarah_ke_exit() {
        let mut graph = cfg("fungsi utama() hasil void { kembalikan }");
        let return_block = graph
            .blocks
            .iter_mut()
            .find(|block| matches!(block.terminator, Some(Terminator::Return { .. })))
            .unwrap();
        return_block.terminator = Some(Terminator::Return {
            target: graph.entry,
            span: Span::default(),
        });
        refresh_edges(&mut graph);
        assert_eq!(verify_cfg(&graph).unwrap_err().kode, "VUE-CFG-020");
    }

    #[test]
    fn verifier_menolak_predecessor_yang_tidak_konsisten() {
        let mut graph =
            cfg("fungsi utama() hasil void { jika benar { vout(1) } jika tidak { vout(2) } }");
        let target = graph
            .blocks
            .iter()
            .find(|block| !block.predecessors.is_empty())
            .unwrap()
            .id;
        graph.blocks[target.0].predecessors.clear();
        assert_eq!(verify_cfg(&graph).unwrap_err().kode, "VUE-CFG-018");
    }

    #[test]
    fn block_sesudah_return_dikenali_unreachable_dan_diabaikan_solver() {
        let graph = cfg(
            "fungsi utama() hasil void { jika benar { kembalikan } jika tidak { kembalikan } vout(99) }",
        );
        verify_cfg(&graph).unwrap();
        let reachable = reachable_blocks(&graph);
        assert!(reachable.len() < graph.blocks.len());
        let solution = solve_fixed_point(&graph, &reachable);
        verify_dataflow(&graph, &reachable, &solution).unwrap();
        assert!(
            graph
                .blocks
                .iter()
                .any(|block| !reachable.contains(&block.id))
        );
    }

    #[test]
    fn solver_loop_mencapai_fixed_point_dengan_back_edge() {
        let graph = cfg(
            "fungsi utama() hasil void { buat sumber: teks = \"data\"; selama benar { buat tujuan: teks = akuisisi sumber } }",
        );
        verify_cfg(&graph).unwrap();
        let reachable = reachable_blocks(&graph);
        let solution = solve_fixed_point(&graph, &reachable);
        verify_dataflow(&graph, &reachable, &solution).unwrap();
        let header = graph
            .blocks
            .iter()
            .find(|block| block.join_kind == Some(JoinKind::LoopHeader))
            .unwrap();
        let id = graph
            .bindings
            .iter()
            .find(|binding| binding.name == "sumber")
            .unwrap()
            .id;
        assert!(matches!(
            solution.masuk[header.id.0].as_ref().unwrap().get(&id),
            Some(StatusPindah::MungkinDipindah {
                melalui: JoinKind::LoopHeader,
                ..
            })
        ));
        assert!(
            header
                .predecessors
                .iter()
                .any(|pred| graph.blocks[pred.0].successors.contains(&header.id))
        );
    }

    #[test]
    fn cabang_return_tidak_mengalir_ke_merge_normal() {
        let graph = cfg("fungsi utama() hasil void { jika benar { kembalikan } vout(1) }");
        verify_cfg(&graph).unwrap();
        let merge = graph
            .blocks
            .iter()
            .find(|block| block.join_kind == Some(JoinKind::Branch))
            .unwrap();
        assert_eq!(merge.predecessors.len(), 1);
        let return_block = graph
            .blocks
            .iter()
            .find(|block| matches!(block.terminator, Some(Terminator::Return { .. })))
            .unwrap();
        assert!(!return_block.successors.contains(&merge.id));
        assert!(return_block.successors.contains(&graph.exit));
    }

    #[test]
    fn break_continue_mengarah_ke_loop_terdekat() {
        let graph = cfg(
            "fungsi utama() hasil void { selama benar { jika benar { lanjutkan } jika tidak { hentikan } } }",
        );
        verify_cfg(&graph).unwrap();
        let header = graph
            .blocks
            .iter()
            .find(|block| block.join_kind == Some(JoinKind::LoopHeader))
            .unwrap();
        let loop_exit = graph
            .blocks
            .iter()
            .find(|block| block.join_kind == Some(JoinKind::LoopExit))
            .unwrap();
        let reachable = reachable_blocks(&graph);
        assert_eq!(
            header
                .predecessors
                .iter()
                .filter(|id| reachable.contains(id))
                .count(),
            2
        ); // preheader + continue
        assert_eq!(
            loop_exit
                .predecessors
                .iter()
                .filter(|id| reachable.contains(id))
                .count(),
            2
        ); // kondisi false + break
    }

    #[test]
    fn binding_id_inner_shadow_berbeda_dari_binding_luar() {
        let graph = cfg(
            "fungsi utama() hasil void { buat nama: teks = \"luar\"; jika benar { buat nama: teks = \"dalam\"; buat tujuan: teks = akuisisi nama } vout(nama) }",
        );
        let ids: Vec<BindingId> = graph
            .bindings
            .iter()
            .filter(|binding| binding.name == "nama")
            .map(|binding| binding.id)
            .collect();
        assert_eq!(ids.len(), 2);
        let moves_inner = graph
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .any(|instruction| instruction.kind == InstructionKind::MovePlace(ids[1]));
        let reads_outer_after_merge = graph
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .any(|instruction| instruction.kind == InstructionKind::ReadPlace(ids[0]));
        assert!(moves_inner);
        assert!(reads_outer_after_merge);
    }

    #[test]
    fn diagnostic_analisis_deterministik() {
        let source = "fungsi utama() hasil void { buat sumber: teks = \"data\"; jika benar { buat tujuan: teks = akuisisi sumber } vout(sumber) }";
        let first = analyze(&function(source)).unwrap_err().to_string();
        let second = analyze(&function(source)).unwrap_err().to_string();
        assert_eq!(first, second);
        assert!(first.contains("mungkin sudah dipindahkan"));
        assert!(first.contains("penggabungan cabang"));
    }
}
