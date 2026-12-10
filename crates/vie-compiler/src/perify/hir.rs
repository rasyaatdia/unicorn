//! Pembentuk CFG Perify yang membaca HIR langsung. Solver CFG netral dipakai bersama;
//! tidak ada konversi HIR ke AST pada jalur ini.
use super::*;
use crate::hir::{HirBlock, HirExpr, HirExprKind, HirFunction, HirStmt, HirStmtKind};

struct Builder {
    cfg: ControlFlowGraph,
    current: Option<BasicBlockId>,
    scopes: Vec<HashMap<crate::hir::BindingId, BindingId>>,
    hir_to_cfg: HashMap<crate::hir::BindingId, BindingId>,
    borrower_loans: HashMap<BindingId, LoanId>,
    loops: Vec<KonteksLoop>,
}

pub(super) fn build_cfg(function: &HirFunction) -> Result<ControlFlowGraph, Diagnostic> {
    let mut builder = Builder::new();
    for parameter in &function.params {
        let id = builder.declare(parameter, parameter.span, false)?;
        builder.cfg.parameter_bindings.push(id);
    }
    builder.lower_block(&function.body, false)?;
    builder.finish()
}

impl Builder {
    fn new() -> Self {
        let mut builder = Self {
            cfg: ControlFlowGraph {
                blocks: Vec::new(),
                entry: BasicBlockId(0),
                exit: BasicBlockId(1),
                bindings: Vec::new(),
                parameter_bindings: Vec::new(),
                loans: Vec::new(),
                borrower_loans: HashMap::new(),
            },
            current: None,
            scopes: vec![HashMap::new()],
            hir_to_cfg: HashMap::new(),
            borrower_loans: HashMap::new(),
            loops: Vec::new(),
        };
        let entry = builder.new_block(None);
        let exit = builder.new_block(None);
        builder.cfg.entry = entry;
        builder.cfg.exit = exit;
        builder.current = Some(entry);
        builder
    }

    fn new_block(&mut self, join: Option<JoinKind>) -> BasicBlockId {
        let id = BasicBlockId(self.cfg.blocks.len());
        self.cfg.blocks.push(BasicBlock {
            id,
            span: None,
            instructions: Vec::new(),
            terminator: None,
            successors: Vec::new(),
            predecessors: Vec::new(),
            join_kind: join,
        });
        id
    }

    fn current(&mut self) -> BasicBlockId {
        if let Some(id) = self.current {
            id
        } else {
            let id = self.new_block(None);
            self.current = Some(id);
            id
        }
    }

    fn append(&mut self, kind: InstructionKind, span: Span) {
        let id = self.current();
        let block = &mut self.cfg.blocks[id.0];
        block.span.get_or_insert(span);
        block.instructions.push(Instruction { kind, span });
    }

    fn terminate(&mut self, term: Terminator) -> Result<(), Diagnostic> {
        let id = self.current();
        if self.cfg.blocks[id.0].terminator.is_some() {
            return Err(galat_cfg(
                "VUE-CFG-001",
                "block menerima lebih dari satu terminator",
                term.span().unwrap_or_default(),
            ));
        }
        if self.cfg.blocks[id.0].span.is_none() {
            self.cfg.blocks[id.0].span = term.span();
        }
        self.cfg.blocks[id.0].terminator = Some(term);
        self.current = None;
        Ok(())
    }

    fn declare(
        &mut self,
        binding: &crate::hir::HirBinding,
        span: Span,
        emit: bool,
    ) -> Result<BindingId, Diagnostic> {
        let scope = self.scopes.last_mut().expect("scope fungsi tersedia");
        if scope.contains_key(&binding.id) {
            return Err(galat_cfg(
                "VUE-SEM-005",
                format!(
                    "binding HIR '{}' dideklarasikan dua kali pada lingkup yang sama",
                    binding.name
                ),
                span,
            ));
        }
        if self.hir_to_cfg.contains_key(&binding.id) {
            return Err(galat_cfg(
                "VUE-HIR-009",
                format!("BindingId HIR {} digunakan berulang", binding.id),
                span,
            ));
        }
        let id = BindingId(self.cfg.bindings.len());
        self.cfg.bindings.push(Binding {
            id,
            name: binding.name.clone(),
            declaration: binding.span,
        });
        scope.insert(binding.id, id);
        self.hir_to_cfg.insert(binding.id, id);
        if emit {
            self.append(InstructionKind::Declare(id), span);
        }
        Ok(id)
    }

    fn resolve(&self, id: crate::hir::BindingId, span: Span) -> Result<BindingId, Diagnostic> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&id).copied())
            .ok_or_else(|| {
                galat_cfg(
                    "VUE-HIR-010",
                    format!("BindingId HIR {id} tidak ditemukan dalam lingkup Perify"),
                    span,
                )
            })
    }

    fn lower_expr(&mut self, expr: &HirExpr) -> Result<(), Diagnostic> {
        match &expr.kind {
            HirExprKind::Local(id) => {
                let binding = self.resolve(*id, expr.span)?;
                self.append(InstructionKind::ReadPlace(binding), expr.span);
            }
            HirExprKind::Borrow { .. } => {
                return Err(galat_cfg(
                    "VUE-LOAN-002",
                    "peminjaman HIR harus disimpan langsung ke binding",
                    expr.span,
                ));
            }
            HirExprKind::Move(value) => {
                let HirExprKind::Local(id) = value.kind else {
                    return Err(galat_cfg(
                        "VUE-PERIFY-003",
                        "vlih HIR saat ini harus memindahkan binding langsung",
                        expr.span,
                    ));
                };
                let binding = self.resolve(id, expr.span)?;
                self.append(InstructionKind::MovePlace(binding), expr.span);
            }
            HirExprKind::Call { args, .. } => {
                for arg in args {
                    self.lower_expr(arg)?;
                }
            }
            HirExprKind::Unary { value, .. } => self.lower_expr(value)?,
            HirExprKind::Binary { left, right, .. } => {
                self.lower_expr(left)?;
                self.lower_expr(right)?;
            }
            HirExprKind::Int(_)
            | HirExprKind::Float(_)
            | HirExprKind::Text(_)
            | HirExprKind::Character(_)
            | HirExprKind::Bool(_) => {}
        }
        Ok(())
    }

    fn emit_scope_ends(&mut self, from_depth: usize) {
        let mut endings: Vec<_> = self
            .scopes
            .iter()
            .skip(from_depth)
            .flat_map(|scope| scope.values().copied())
            .filter_map(|binding| {
                self.borrower_loans
                    .get(&binding)
                    .copied()
                    .map(|loan| (loan, self.cfg.bindings[binding.0].declaration))
            })
            .collect();
        endings.sort_by_key(|(loan, _)| std::cmp::Reverse(loan.0));
        for (loan, span) in endings {
            self.append(
                InstructionKind::EndLoan {
                    id: loan,
                    explicit: false,
                },
                span,
            );
        }
    }

    fn lower_block(&mut self, block: &HirBlock, nested: bool) -> Result<(), Diagnostic> {
        if nested {
            self.scopes.push(HashMap::new());
        }
        let depth = self.scopes.len() - 1;
        for stmt in &block.statements {
            self.lower_stmt(stmt)?;
        }
        if nested && self.current.is_some() {
            self.emit_scope_ends(depth);
        }
        if nested {
            self.scopes.pop();
        }
        Ok(())
    }

    fn lower_stmt(&mut self, stmt: &HirStmt) -> Result<(), Diagnostic> {
        let current = self.current();
        match &stmt.kind {
            HirStmtKind::Let { binding, value } => {
                if let HirExprKind::Borrow {
                    mutable,
                    value: owner_expr,
                } = &value.kind
                {
                    let HirExprKind::Local(owner_hir) = owner_expr.kind else {
                        return Err(galat_cfg(
                            "VUE-LOAN-002",
                            "peminjaman HIR hanya menerima binding langsung",
                            value.span,
                        ));
                    };
                    let owner = self.resolve(owner_hir, owner_expr.span)?;
                    let parent = self.borrower_loans.get(&owner).copied();
                    let borrower = self.declare(binding, stmt.span, true)?;
                    let Some(raw_loan_id) = binding.loan_id else {
                        return Err(galat_cfg(
                            "VUE-HIR-011",
                            "binding borrower HIR tidak membawa LoanId",
                            stmt.span,
                        ));
                    };
                    let loan_id = LoanId(raw_loan_id as usize);
                    if loan_id.0 != self.cfg.loans.len() {
                        return Err(galat_cfg(
                            "VUE-HIR-012",
                            "LoanId HIR duplikat atau tidak berurutan",
                            stmt.span,
                        ));
                    }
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
                    if parent.is_some_and(|id| {
                        self.cfg.loans[id.0].kind == BorrowKind::Shared
                            && kind == BorrowKind::Exclusive
                    }) {
                        return Err(galat_cfg(
                            "VUE-LOAN-018",
                            "peminjaman eksklusif tidak dapat dibuat dari peminjam bersama",
                            value.span,
                        ));
                    }
                    self.cfg.loans.push(Loan {
                        id: loan_id,
                        owner,
                        borrower,
                        place,
                        kind,
                        origin: value.span,
                        parent,
                        state: LoanState::Active,
                    });
                    self.cfg.borrower_loans.insert(borrower, loan_id);
                    self.borrower_loans.insert(borrower, loan_id);
                    let event = if parent.is_some() {
                        InstructionKind::ReborrowPlace(loan_id)
                    } else if *mutable {
                        InstructionKind::CreateExclusiveLoan(loan_id)
                    } else {
                        InstructionKind::CreateSharedLoan(loan_id)
                    };
                    self.append(event, value.span);
                } else {
                    self.lower_expr(value)?;
                    self.declare(binding, stmt.span, true)?;
                }
            }
            HirStmtKind::Assign { target, value } => {
                self.lower_expr(value)?;
                let target = self.resolve(*target, stmt.span)?;
                self.append(InstructionKind::WritePlace(target), stmt.span);
            }
            HirStmtKind::EndBorrow { binding } => {
                let borrower = self.resolve(*binding, stmt.span)?;
                let Some(id) = self.borrower_loans.get(&borrower).copied() else {
                    return Err(galat_cfg(
                        "VUE-LOAN-003",
                        "binding HIR bukan peminjam",
                        stmt.span,
                    ));
                };
                self.append(InstructionKind::EndLoan { id, explicit: true }, stmt.span);
            }
            HirStmtKind::Print(expr) | HirStmtKind::PrintErr(expr) | HirStmtKind::Expr(expr) => {
                self.lower_expr(expr)?
            }
            HirStmtKind::LibraryCall { args, .. } => {
                for arg in args {
                    self.lower_expr(arg)?;
                }
            }
            HirStmtKind::Return(value) => {
                if let Some(value) = value {
                    self.lower_expr(value)?;
                }
                self.emit_scope_ends(0);
                self.terminate(Terminator::Return {
                    target: self.cfg.exit,
                    span: stmt.span,
                })?;
            }
            HirStmtKind::If { cond, yes, no } => {
                self.lower_expr(cond)?;
                let then_block = self.new_block(None);
                let else_block = self.new_block(None);
                let merge = self.new_block(Some(JoinKind::Branch));
                self.cfg.blocks[current.0].terminator = Some(Terminator::Branch {
                    then_block,
                    else_block,
                    span: stmt.span,
                });
                self.current = Some(then_block);
                self.lower_block(yes, true)?;
                if self.current.is_some() {
                    self.terminate(Terminator::Goto {
                        target: merge,
                        span: Some(stmt.span),
                    })?;
                }
                self.current = Some(else_block);
                self.lower_block(no, true)?;
                if self.current.is_some() {
                    self.terminate(Terminator::Goto {
                        target: merge,
                        span: Some(stmt.span),
                    })?;
                }
                self.current = Some(merge);
            }
            HirStmtKind::Loop { cond, body } => {
                let header = self.new_block(Some(JoinKind::LoopHeader));
                let body_block = self.new_block(None);
                let exit = self.new_block(Some(JoinKind::LoopExit));
                self.terminate(Terminator::Goto {
                    target: header,
                    span: Some(stmt.span),
                })?;
                self.current = Some(header);
                self.lower_expr(cond)?;
                self.terminate(Terminator::Branch {
                    then_block: body_block,
                    else_block: exit,
                    span: stmt.span,
                })?;
                self.loops.push(KonteksLoop {
                    header,
                    keluar: exit,
                    scope_depth: self.scopes.len(),
                });
                self.current = Some(body_block);
                self.lower_block(body, true)?;
                if self.current.is_some() {
                    self.terminate(Terminator::Goto {
                        target: header,
                        span: Some(stmt.span),
                    })?;
                }
                self.loops.pop();
                self.current = Some(exit);
            }
            HirStmtKind::Break => {
                let Some(ctx) = self.loops.last().copied() else {
                    return Err(galat_cfg(
                        "VUE-CFG-002",
                        "hentikan HIR tanpa loop aktif",
                        stmt.span,
                    ));
                };
                self.emit_scope_ends(ctx.scope_depth);
                self.terminate(Terminator::Goto {
                    target: ctx.keluar,
                    span: Some(stmt.span),
                })?;
            }
            HirStmtKind::Continue => {
                let Some(ctx) = self.loops.last().copied() else {
                    return Err(galat_cfg(
                        "VUE-CFG-003",
                        "lanjutkan HIR tanpa loop aktif",
                        stmt.span,
                    ));
                };
                self.emit_scope_ends(ctx.scope_depth);
                self.terminate(Terminator::Goto {
                    target: ctx.header,
                    span: Some(stmt.span),
                })?;
            }
        }
        Ok(())
    }

    fn finish(mut self) -> Result<ControlFlowGraph, Diagnostic> {
        if self.current.is_some() {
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
