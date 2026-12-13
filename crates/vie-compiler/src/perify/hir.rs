//! Pembentuk CFG Perify yang membaca HIR langsung. Solver CFG netral dipakai bersama;
//! tidak ada konversi HIR ke AST pada jalur ini.
use super::*;
use crate::hir::{HirBlock, HirExpr, HirExprKind, HirFunction, HirStmt, HirStmtKind};
use vie_syntax::StructDecl;

struct Builder {
    cfg: ControlFlowGraph,
    current: Option<BasicBlockId>,
    scopes: Vec<HashMap<crate::hir::BindingId, BindingId>>,
    hir_to_cfg: HashMap<crate::hir::BindingId, BindingId>,
    borrower_loans: HashMap<BindingId, LoanId>,
    binding_scope_depth: HashMap<BindingId, usize>,
    param_derived: HashSet<BindingId>,
    hir_loan_offset: usize,
    call_reference_origins: HashMap<String, HashMap<Vec<u32>, Vec<(usize, Vec<u32>)>>>,
    structs: Vec<StructDecl>,
    loops: Vec<KonteksLoop>,
}

#[allow(dead_code)]
pub(super) fn build_cfg(function: &HirFunction) -> Result<ControlFlowGraph, Diagnostic> {
    build_cfg_with_structs(function, &[])
}

pub(super) fn build_cfg_with_structs(
    function: &HirFunction,
    structs: &[StructDecl],
) -> Result<ControlFlowGraph, Diagnostic> {
    let summaries =
        crate::hir::hir_call_reference_origins(std::slice::from_ref(function), structs)?;
    build_cfg_with_reference_origins(function, structs, &summaries)
}

pub(super) fn build_cfg_with_reference_origins(
    function: &HirFunction,
    structs: &[StructDecl],
    call_reference_origins: &HashMap<String, HashMap<Vec<u32>, Vec<(usize, Vec<u32>)>>>,
) -> Result<ControlFlowGraph, Diagnostic> {
    let mut builder = Builder::new(structs, call_reference_origins.clone());
    let mut parameter_references = Vec::new();
    for parameter in &function.params {
        let id = builder.declare(parameter, parameter.span, false)?;
        builder.cfg.parameter_bindings.push(id);
        for reference in
            crate::reference::collect_stored_references(&parameter.ty, structs).into_iter()
        {
            parameter_references.push((id, parameter.span, reference));
        }
        if matches!(parameter.ty, Type::Reference { .. })
            || crate::contains_stored_reference(&parameter.ty, structs)
        {
            builder.param_derived.insert(id);
        }
    }
    builder.hir_loan_offset = parameter_references.len();
    for (parameter, origin, reference) in parameter_references {
        let id = LoanId(builder.cfg.loans.len());
        let owner = BindingId(builder.cfg.bindings.len());
        builder.cfg.bindings.push(Binding {
            id: owner,
            name: format!("$param_ref_{}_{}", parameter.0, id.0),
            declaration: origin,
            ty: Some(reference.referent.clone()),
        });
        builder.cfg.parameter_bindings.push(owner);
        let place = Place {
            binding: owner,
            projections: Vec::new(),
        };
        builder.cfg.loans.push(Loan {
            id,
            owner,
            borrower: parameter,
            place,
            kind: if reference.kind == vie_syntax::ReferenceKind::Exclusive {
                BorrowKind::Exclusive
            } else {
                BorrowKind::Shared
            },
            origin,
            parent: None,
            state: LoanState::Active,
        });
        if reference.path.is_empty()
            && builder.cfg.bindings[parameter.0]
                .ty
                .as_ref()
                .is_some_and(|ty| matches!(ty, Type::Reference { .. }))
        {
            builder.cfg.borrower_loans.insert(parameter, id);
            builder.borrower_loans.insert(parameter, id);
        } else {
            builder
                .cfg
                .holder_loans
                .entry(parameter)
                .or_default()
                .push((reference.path, id));
        }
    }
    builder.lower_block(&function.body, false)?;
    builder.finish()
}

impl Builder {
    fn new(
        structs: &[StructDecl],
        call_reference_origins: HashMap<String, HashMap<Vec<u32>, Vec<(usize, Vec<u32>)>>>,
    ) -> Self {
        let mut builder = Self {
            cfg: ControlFlowGraph {
                blocks: Vec::new(),
                entry: BasicBlockId(0),
                exit: BasicBlockId(1),
                bindings: Vec::new(),
                parameter_bindings: Vec::new(),
                loans: Vec::new(),
                borrower_loans: HashMap::new(),
                holder_loans: HashMap::new(),
            },
            current: None,
            scopes: vec![HashMap::new()],
            hir_to_cfg: HashMap::new(),
            borrower_loans: HashMap::new(),
            binding_scope_depth: HashMap::new(),
            param_derived: HashSet::new(),
            hir_loan_offset: 0,
            call_reference_origins,
            structs: structs.to_vec(),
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
        block.instructions.push(Instruction {
            kind,
            span,
            place: None,
        });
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
        let depth = self.scopes.len().saturating_sub(1);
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
            ty: Some(binding.ty.clone()),
        });
        self.binding_scope_depth.insert(id, depth);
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

    fn projected_place(&self, expr: &HirExpr) -> Option<Place> {
        match &expr.kind {
            HirExprKind::Local(id) => Some(Place {
                binding: self.resolve(*id, expr.span).ok()?,
                projections: Vec::new(),
            }),
            HirExprKind::Field { value, index } => {
                let mut place = self.projected_place(value)?;
                place.projections.push(place::Projection::Field(*index));
                Some(place)
            }
            _ => None,
        }
    }

    fn dereferenced_loan(&self, expr: &HirExpr) -> Result<Option<LoanId>, Diagnostic> {
        let HirExprKind::Deref(reference) = &expr.kind else {
            return Ok(None);
        };
        Ok(self
            .resolve_expr_loans(reference)?
            .into_iter()
            .find_map(|(path, loan)| path.is_empty().then_some(loan)))
    }

    fn append_access(&mut self, kind: InstructionKind, place: Place, span: Span) {
        let id = self.current();
        let block = &mut self.cfg.blocks[id.0];
        block.span.get_or_insert(span);
        block.instructions.push(Instruction {
            kind,
            span,
            place: Some(place),
        });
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
                let Some(place) = self.projected_place(value) else {
                    return Err(galat_cfg(
                        "VUE-PERIFY-003",
                        "vlih HIR hanya menerima binding atau field Struct yang teridentifikasi",
                        expr.span,
                    ));
                };
                if place.projections.is_empty() {
                    self.append(InstructionKind::MovePlace(place.binding), expr.span);
                } else {
                    self.append_access(InstructionKind::MovePlace(place.binding), place, expr.span);
                }
            }
            HirExprKind::Construct { fields, .. } => {
                for (_, value) in fields {
                    self.lower_expr(value)?;
                }
            }
            HirExprKind::Field { value, .. } => {
                if let Some(place) = self.projected_place(expr) {
                    self.append_access(InstructionKind::ReadPlace(place.binding), place, expr.span);
                } else {
                    self.lower_expr(value)?;
                }
            }
            HirExprKind::Call { args, .. } => {
                let mut passed_loans = HashMap::new();
                for argument in args {
                    for (_, loan) in self.resolve_expr_loans(argument)? {
                        let kind = self
                            .cfg
                            .loans
                            .get(loan.0)
                            .map(|loan| loan.kind)
                            .ok_or_else(|| {
                                galat_cfg(
                                    "VUE-CFG-024",
                                    "argumen memuat loan reference yang tidak terdaftar",
                                    argument.span,
                                )
                            })?;
                        if passed_loans.insert(loan, kind).is_some_and(|prior| {
                            prior == BorrowKind::Exclusive || kind == BorrowKind::Exclusive
                        }) {
                            return Err(galat_cfg(
                                "VUE-REF-016",
                                "satu loan tidak boleh diteruskan ke argumen yang aliasnya konflik",
                                argument.span,
                            ));
                        }
                    }
                }
                for arg in args {
                    if let HirExprKind::Local(id) = arg.kind
                        && let Ok(cfg_id) = self.resolve(id, arg.span)
                        && self.cfg.holder_loans.get(&cfg_id).is_some_and(|entries| {
                            entries.iter().any(|(_, loan_id)| {
                                self.cfg.loans[loan_id.0].kind == BorrowKind::Exclusive
                            })
                        })
                    {
                        self.append(InstructionKind::MovePlace(cfg_id), arg.span);
                    } else {
                        self.lower_expr(arg)?;
                    }
                }
            }
            HirExprKind::Unary { value, .. } => self.lower_expr(value)?,
            HirExprKind::Deref(value) => self.lower_expr(value)?,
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

    fn loan_is_held_elsewhere(
        &self,
        loan: LoanId,
        excluding_binding: Option<BindingId>,
        dying: &HashSet<BindingId>,
    ) -> bool {
        let in_borrowers = self.borrower_loans.iter().any(|(alias, candidate)| {
            *candidate == loan && Some(*alias) != excluding_binding && !dying.contains(alias)
        });
        let in_holders = self.cfg.holder_loans.iter().any(|(alias, entries)| {
            Some(*alias) != excluding_binding
                && !dying.contains(alias)
                && entries.iter().any(|(_, candidate)| *candidate == loan)
        });
        in_borrowers || in_holders
    }

    fn loan_is_held_outside_path(
        &self,
        loan: LoanId,
        holder: BindingId,
        replaced_path: &[u32],
    ) -> bool {
        self.borrower_loans
            .iter()
            .any(|(_, candidate)| *candidate == loan)
            || self.cfg.holder_loans.iter().any(|(alias, entries)| {
                entries.iter().any(|(path, candidate)| {
                    *candidate == loan
                        && (*alias != holder
                            || !(path.starts_with(replaced_path)
                                || replaced_path.starts_with(path.as_slice())))
                })
            })
    }

    fn assign_field_replaces_reference_subtree(&self, root: BindingId, fields: &[u32]) -> bool {
        let Some(mut ty) = self.cfg.bindings.get(root.0).and_then(|b| b.ty.clone()) else {
            return false;
        };
        for index in fields {
            let Type::Struct(name) = ty else { return false };
            let Some(field) = self
                .structs
                .iter()
                .find(|decl| decl.name == name)
                .and_then(|decl| decl.fields.get(*index as usize))
            else {
                return false;
            };
            ty = field.ty.clone();
        }
        matches!(ty, Type::Struct(_)) && crate::contains_stored_reference(&ty, &self.structs)
    }

    fn assign_field_reference_type(&self, root: BindingId, fields: &[u32]) -> Option<Type> {
        let mut ty = self.cfg.bindings.get(root.0)?.ty.clone()?;
        for index in fields {
            let Type::Struct(name) = ty else { return None };
            ty = self
                .structs
                .iter()
                .find(|decl| decl.name == name)?
                .fields
                .get(*index as usize)?
                .ty
                .clone();
        }
        matches!(ty, Type::Reference { .. }).then_some(ty)
    }

    fn emit_scope_ends(&mut self, from_depth: usize) {
        let dying: HashSet<_> = self
            .scopes
            .iter()
            .skip(from_depth)
            .flat_map(|scope| scope.values().copied())
            .collect();
        let mut endings = BTreeMap::<LoanId, Span>::new();
        for binding in &dying {
            if let Some(loan) = self.borrower_loans.get(binding).copied()
                && !self.loan_is_held_elsewhere(loan, None, &dying)
            {
                endings
                    .entry(loan)
                    .or_insert(self.cfg.bindings[binding.0].declaration);
            }
            if let Some(entries) = self.cfg.holder_loans.get(binding) {
                for (_, loan) in entries {
                    if !self.loan_is_held_elsewhere(*loan, None, &dying) {
                        endings
                            .entry(*loan)
                            .or_insert(self.cfg.bindings[binding.0].declaration);
                    }
                }
            }
        }
        for (loan, span) in endings.into_iter().rev() {
            self.append(
                InstructionKind::EndLoan {
                    id: loan,
                    explicit: false,
                },
                span,
            );
        }
    }

    fn lower_non_borrow_fields(&mut self, value: &HirExpr) -> Result<(), Diagnostic> {
        match &value.kind {
            HirExprKind::Construct { fields, .. } => {
                for (_, field_val) in fields {
                    match &field_val.kind {
                        HirExprKind::Borrow { .. } => {}
                        HirExprKind::Construct { .. } => self.lower_non_borrow_fields(field_val)?,
                        _ => self.lower_expr(field_val)?,
                    }
                }
            }
            _ => self.lower_expr(value)?,
        }
        Ok(())
    }

    fn resolve_expr_loans(&self, expr: &HirExpr) -> Result<Vec<(Vec<u32>, LoanId)>, Diagnostic> {
        match &expr.kind {
            HirExprKind::Local(id) => {
                if let Ok(cfg_id) = self.resolve(*id, expr.span) {
                    if let Some(loan) = self.borrower_loans.get(&cfg_id).copied() {
                        return Ok(vec![(Vec::new(), loan)]);
                    }
                    if let Some(entries) = self.cfg.holder_loans.get(&cfg_id) {
                        return Ok(entries.clone());
                    }
                }
                Ok(Vec::new())
            }
            HirExprKind::Move(value) => self.resolve_expr_loans(value),
            HirExprKind::Field { .. } => {
                if let Some(place) = self.projected_place(expr) {
                    let prefix: Vec<u32> = place
                        .projections
                        .iter()
                        .filter_map(|p| match p {
                            place::Projection::Field(idx) => Some(*idx),
                            _ => None,
                        })
                        .collect();
                    if let Some(entries) = self.cfg.holder_loans.get(&place.binding) {
                        return Ok(entries
                            .iter()
                            .filter_map(|(path, loan)| {
                                path.strip_prefix(prefix.as_slice())
                                    .map(|rest| (rest.to_vec(), *loan))
                            })
                            .collect());
                    }
                }
                let HirExprKind::Field { index, value } = &expr.kind else {
                    unreachable!()
                };
                Ok(self
                    .resolve_expr_loans(value)?
                    .into_iter()
                    .filter_map(|(path, loan)| {
                        (path.first() == Some(index)).then(|| (path[1..].to_vec(), loan))
                    })
                    .collect())
            }
            HirExprKind::Deref(value) => self.resolve_expr_loans(value),
            HirExprKind::Call { name, args } => {
                if crate::reference::collect_stored_references(&expr.ty, &self.structs).is_empty() {
                    return Ok(Vec::new());
                }
                let Some(summary) = self.call_reference_origins.get(name) else {
                    return Err(galat_cfg(
                        "VUE-REF-022",
                        format!("provenance field hasil fungsi '{name}' tidak tersedia"),
                        expr.span,
                    ));
                };
                let mut out = Vec::new();
                for (result_path, origins) in summary {
                    for (parameter, argument_path) in origins {
                        let Some(argument) = args.get(*parameter) else {
                            return Err(galat_cfg(
                                "VUE-REF-022",
                                format!(
                                    "summary fungsi '{name}' menunjuk parameter {parameter} yang tidak ada"
                                ),
                                expr.span,
                            ));
                        };
                        let loans = self.resolve_expr_loans(argument)?;
                        let mut found = false;
                        for (path, loan) in loans {
                            if path == *argument_path {
                                found = true;
                                let item = (result_path.clone(), loan);
                                if !out.contains(&item) {
                                    out.push(item);
                                }
                            }
                        }
                        if !found {
                            return Err(galat_cfg(
                                "VUE-REF-022",
                                format!(
                                    "origin reference parameter {parameter} pada path {:?} tidak memiliki loan aktif yang terdaftar",
                                    argument_path
                                ),
                                argument.span,
                            ));
                        }
                    }
                }
                Ok(out)
            }
            _ => Ok(Vec::new()),
        }
    }

    fn expr_is_param_derived(&self, expr: &HirExpr) -> bool {
        match &expr.kind {
            HirExprKind::Local(id) => self
                .resolve(*id, expr.span)
                .is_ok_and(|cfg_id| self.param_derived.contains(&cfg_id)),
            HirExprKind::Move(value)
            | HirExprKind::Field { value, .. }
            | HirExprKind::Deref(value) => self.expr_is_param_derived(value),
            HirExprKind::Borrow { value, .. } => {
                let mut cursor = value.as_ref();
                while let HirExprKind::Field { value: inner, .. } = &cursor.kind {
                    cursor = inner;
                }
                matches!(
                    &cursor.kind,
                    HirExprKind::Deref(target) if self.expr_is_param_derived(target)
                )
            }
            HirExprKind::Call { args, .. } => args.iter().any(|a| self.expr_is_param_derived(a)),
            HirExprKind::Construct { fields, .. } => {
                fields.iter().any(|(_, v)| self.expr_is_param_derived(v))
            }
            _ => false,
        }
    }

    fn lower_value_loans(
        &mut self,
        value: &HirExpr,
        holder: BindingId,
        prefix: Vec<u32>,
        _span: Span,
    ) -> Result<(), Diagnostic> {
        match &value.kind {
            HirExprKind::Construct { fields, .. } => {
                for (field_idx, field_expr) in fields {
                    let mut field_path = prefix.clone();
                    field_path.push(*field_idx);
                    match &field_expr.ty {
                        Type::Reference { kind: ref_kind, .. } => match &field_expr.kind {
                            HirExprKind::Borrow {
                                mutable,
                                value: owner_expr,
                            } => {
                                let Type::Reference { region, .. } = field_expr.ty else {
                                    unreachable!()
                                };
                                let Some(mut place) = self.projected_place(owner_expr) else {
                                    return Err(galat_cfg(
                                        "VUE-REF-022",
                                        "origin reference field harus berupa owner place yang dapat dibuktikan",
                                        field_expr.span,
                                    ));
                                };
                                let owner = place.binding;
                                let owner_depth =
                                    self.binding_scope_depth.get(&owner).copied().unwrap_or(0);
                                let holder_depth =
                                    self.binding_scope_depth.get(&holder).copied().unwrap_or(0);
                                if owner_depth > holder_depth {
                                    return Err(galat_cfg(
                                        "VUE-REF-025",
                                        "reference field tidak boleh menunjuk owner dengan scope lebih pendek dari struct pemegang",
                                        field_expr.span,
                                    ));
                                }
                                let parent = self.borrower_loans.get(&owner).copied();
                                if let Some(parent_id) = parent {
                                    let mut parent_place =
                                        self.cfg.loans[parent_id.0].place.clone();
                                    parent_place.projections.extend(place.projections);
                                    place = parent_place;
                                }
                                let loan_id = LoanId(self.hir_loan_offset + region.0 as usize);
                                if loan_id.0 != self.cfg.loans.len() {
                                    return Err(galat_cfg(
                                        "VUE-HIR-012",
                                        "LoanId reference field tidak deterministik atau tidak berurutan",
                                        field_expr.span,
                                    ));
                                }
                                let kind = if *mutable {
                                    BorrowKind::Exclusive
                                } else {
                                    BorrowKind::Shared
                                };
                                if parent.is_some_and(|id| {
                                    self.cfg.loans[id.0].kind == BorrowKind::Shared
                                        && kind == BorrowKind::Exclusive
                                }) {
                                    return Err(galat_cfg(
                                        "VUE-LOAN-018",
                                        "peminjaman eksklusif tidak dapat dibuat dari peminjam bersama",
                                        field_expr.span,
                                    ));
                                }
                                self.cfg.loans.push(Loan {
                                    id: loan_id,
                                    owner,
                                    borrower: holder,
                                    place,
                                    kind,
                                    origin: field_expr.span,
                                    parent,
                                    state: LoanState::Active,
                                });
                                self.cfg
                                    .holder_loans
                                    .entry(holder)
                                    .or_default()
                                    .push((field_path, loan_id));
                                self.append(
                                    if parent.is_some() {
                                        InstructionKind::ReborrowPlace(loan_id)
                                    } else if *mutable {
                                        InstructionKind::CreateExclusiveLoan(loan_id)
                                    } else {
                                        InstructionKind::CreateSharedLoan(loan_id)
                                    },
                                    field_expr.span,
                                );
                            }
                            _ => {
                                if *ref_kind == vie_syntax::ReferenceKind::Exclusive
                                    && !matches!(
                                        field_expr.kind,
                                        HirExprKind::Move(_) | HirExprKind::Call { .. }
                                    )
                                {
                                    return Err(galat_cfg(
                                        "VUE-REF-022",
                                        "exclusive reference field HIR harus berasal dari vpinm, vlih, atau hasil call",
                                        field_expr.span,
                                    ));
                                }
                                let loans = self.resolve_expr_loans(field_expr)?;
                                if loans.is_empty() {
                                    if !self.expr_is_param_derived(field_expr) {
                                        return Err(galat_cfg(
                                            "VUE-REF-022",
                                            "origin reference field HIR tidak dapat dibuktikan",
                                            field_expr.span,
                                        ));
                                    }
                                } else {
                                    for (_, loan_id) in loans {
                                        if matches!(field_expr.kind, HirExprKind::Call { .. }) {
                                            let parent_loan = self.cfg.loans[loan_id.0].clone();
                                            let Type::Reference { region, .. } = field_expr.ty
                                            else {
                                                unreachable!()
                                            };
                                            let child_id =
                                                LoanId(self.hir_loan_offset + region.0 as usize);
                                            if child_id.0 != self.cfg.loans.len() {
                                                return Err(galat_cfg(
                                                    "VUE-HIR-012",
                                                    "LoanId call reborrow field HIR tidak berurutan",
                                                    field_expr.span,
                                                ));
                                            }
                                            let kind = if *ref_kind
                                                == vie_syntax::ReferenceKind::Exclusive
                                            {
                                                BorrowKind::Exclusive
                                            } else {
                                                BorrowKind::Shared
                                            };
                                            if parent_loan.kind == BorrowKind::Shared
                                                && kind == BorrowKind::Exclusive
                                            {
                                                return Err(galat_cfg(
                                                    "VUE-LOAN-018",
                                                    "peminjaman eksklusif tidak dapat dibuat dari peminjam bersama",
                                                    field_expr.span,
                                                ));
                                            }
                                            self.cfg.loans.push(Loan {
                                                id: child_id,
                                                owner: parent_loan.owner,
                                                borrower: holder,
                                                place: parent_loan.place,
                                                kind,
                                                origin: field_expr.span,
                                                parent: Some(loan_id),
                                                state: LoanState::Active,
                                            });
                                            self.cfg
                                                .holder_loans
                                                .entry(holder)
                                                .or_default()
                                                .push((field_path.clone(), child_id));
                                            self.append(
                                                InstructionKind::ReborrowPlace(child_id),
                                                field_expr.span,
                                            );
                                        } else {
                                            self.cfg
                                                .holder_loans
                                                .entry(holder)
                                                .or_default()
                                                .push((field_path.clone(), loan_id));
                                        }
                                    }
                                }
                            }
                        },
                        Type::Struct(_)
                            if crate::contains_stored_reference(&field_expr.ty, &self.structs) =>
                        {
                            self.lower_value_loans(field_expr, holder, field_path, _span)?;
                        }
                        _ => {}
                    }
                }
            }
            HirExprKind::Move(moved) => {
                let loans = self.resolve_expr_loans(value)?;
                let source_place = self.projected_place(moved);
                let source_path: Vec<u32> = source_place
                    .as_ref()
                    .map(|place| {
                        place
                            .projections
                            .iter()
                            .filter_map(|projection| match projection {
                                place::Projection::Field(index) => Some(*index),
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                if let Some(source) = source_place.map(|place| place.binding)
                    && let Some(entries) = self.cfg.holder_loans.get_mut(&source)
                {
                    entries.retain(|(path, _)| !path.starts_with(source_path.as_slice()));
                }
                let entry = self.cfg.holder_loans.entry(holder).or_default();
                for (subpath, loan_id) in loans {
                    let mut full_path = prefix.clone();
                    full_path.extend(subpath);
                    let item = (full_path, loan_id);
                    if !entry.contains(&item) {
                        entry.push(item);
                    }
                }
            }
            HirExprKind::Local(_) | HirExprKind::Field { .. } => {
                let loans = self.resolve_expr_loans(value)?;
                let entry = self.cfg.holder_loans.entry(holder).or_default();
                for (subpath, loan_id) in loans {
                    let mut full_path = prefix.clone();
                    full_path.extend(subpath);
                    let item = (full_path, loan_id);
                    if !entry.contains(&item) {
                        entry.push(item);
                    }
                }
            }
            HirExprKind::Call { .. } => {
                for (subpath, loan_id) in self.resolve_expr_loans(value)? {
                    let mut full_path = prefix.clone();
                    full_path.extend(subpath);
                    let entry = self.cfg.holder_loans.entry(holder).or_default();
                    let item = (full_path, loan_id);
                    if !entry.contains(&item) {
                        entry.push(item);
                    }
                }
            }
            _ => {}
        }
        Ok(())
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
                    let parent_from_field = self.dereferenced_loan(owner_expr)?;
                    let Some(mut place) = self.projected_place(owner_expr).or_else(|| {
                        parent_from_field
                            .and_then(|loan| self.cfg.loans.get(loan.0))
                            .map(|loan| loan.place.clone())
                    }) else {
                        return Err(galat_cfg(
                            "VUE-LOAN-002",
                            "peminjaman HIR hanya menerima binding atau field Struct teridentifikasi",
                            value.span,
                        ));
                    };
                    let owner = place.binding;
                    let parent =
                        parent_from_field.or_else(|| self.borrower_loans.get(&owner).copied());
                    let borrower = self.declare(binding, stmt.span, true)?;
                    let Some(raw_loan_id) = binding.loan_id else {
                        return Err(galat_cfg(
                            "VUE-HIR-011",
                            "binding borrower HIR tidak membawa LoanId",
                            stmt.span,
                        ));
                    };
                    let loan_id = LoanId(self.hir_loan_offset + raw_loan_id as usize);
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
                    if let Some(parent_id) = parent
                        && parent_from_field.is_none()
                    {
                        let mut parent_place = self.cfg.loans[parent_id.0].place.clone();
                        parent_place.projections.extend(place.projections);
                        place = parent_place;
                    }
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
                    self.lower_non_borrow_fields(value)?;
                    let borrower = self.declare(binding, stmt.span, true)?;
                    if let Type::Reference { region, .. } = binding.ty
                        && let Some(origin_loan) = self.borrower_loans.iter().find_map(|(candidate, loan)| {
                            matches!(self.cfg.bindings[candidate.0].ty.as_ref(), Some(Type::Reference { region: candidate_region, .. }) if *candidate_region == region).then_some(*loan)
                        })
                    {
                        self.cfg.borrower_loans.insert(borrower, origin_loan);
                        self.borrower_loans.insert(borrower, origin_loan);
                    }
                    if let (HirExprKind::Call { .. }, Type::Reference { kind, region, .. }) =
                        (&value.kind, &binding.ty)
                    {
                        let origins = self.resolve_expr_loans(value)?;
                        if origins.len() == 1 {
                            let parent_id = origins[0].1;
                            let parent_loan = self.cfg.loans[parent_id.0].clone();
                            let loan_id = LoanId(self.hir_loan_offset + region.0 as usize);
                            if loan_id.0 != self.cfg.loans.len() {
                                return Err(galat_cfg(
                                    "VUE-HIR-012",
                                    "LoanId call reborrow HIR tidak deterministik atau tidak berurutan",
                                    value.span,
                                ));
                            }
                            let kind = if *kind == vie_syntax::ReferenceKind::Exclusive {
                                BorrowKind::Exclusive
                            } else {
                                BorrowKind::Shared
                            };
                            if parent_loan.kind == BorrowKind::Shared
                                && kind == BorrowKind::Exclusive
                            {
                                return Err(galat_cfg(
                                    "VUE-LOAN-018",
                                    "peminjaman eksklusif tidak dapat dibuat dari peminjam bersama",
                                    value.span,
                                ));
                            }
                            self.cfg.loans.push(Loan {
                                id: loan_id,
                                owner: parent_loan.owner,
                                borrower,
                                place: parent_loan.place,
                                kind,
                                origin: value.span,
                                parent: Some(parent_id),
                                state: LoanState::Active,
                            });
                            self.cfg.borrower_loans.insert(borrower, loan_id);
                            self.borrower_loans.insert(borrower, loan_id);
                            self.append(InstructionKind::ReborrowPlace(loan_id), value.span);
                        }
                    }
                    let moved_origin = if let HirExprKind::Move(inner) = &value.kind {
                        match inner.kind {
                            HirExprKind::Local(id) => self.resolve(id, inner.span).ok(),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(origin) = moved_origin
                        && let Some(loan) = self.borrower_loans.get(&origin).copied()
                    {
                        self.cfg.borrower_loans.insert(borrower, loan);
                        self.borrower_loans.insert(borrower, loan);
                    }
                    if self.expr_is_param_derived(value) {
                        self.param_derived.insert(borrower);
                    }
                    if crate::contains_stored_reference(&binding.ty, &self.structs) {
                        self.lower_value_loans(value, borrower, Vec::new(), stmt.span)?;
                    }
                }
            }
            HirStmtKind::Assign { target, value } => {
                self.lower_non_borrow_fields(value)?;
                let target = self.resolve(*target, stmt.span)?;
                let is_struct_ref = self
                    .cfg
                    .bindings
                    .get(target.0)
                    .and_then(|b| b.ty.as_ref())
                    .is_some_and(|t| crate::contains_stored_reference(t, &self.structs));
                if is_struct_ref {
                    let old_loans = self
                        .cfg
                        .holder_loans
                        .get(&target)
                        .cloned()
                        .unwrap_or_default();
                    let dying = HashSet::new();
                    for (_, old_loan) in &old_loans {
                        if !self.loan_is_held_elsewhere(*old_loan, Some(target), &dying) {
                            self.append(
                                InstructionKind::EndLoan {
                                    id: *old_loan,
                                    explicit: false,
                                },
                                stmt.span,
                            );
                        }
                    }
                    let same_depth = self.scopes.len().saturating_sub(1)
                        == self.binding_scope_depth.get(&target).copied().unwrap_or(0);
                    if same_depth {
                        self.cfg.holder_loans.remove(&target);
                    }
                    self.lower_value_loans(value, target, Vec::new(), stmt.span)?;
                }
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
            HirStmtKind::AssignField {
                target,
                fields,
                value,
            } => {
                let binding = self.resolve(*target, stmt.span)?;
                let replaces_reference_subtree =
                    self.assign_field_replaces_reference_subtree(binding, fields);
                let reference_field = self
                    .assign_field_reference_type(binding, fields)
                    .is_some_and(|target_ty| {
                        matches!(value.ty, Type::Reference { .. })
                            && crate::reference::parameter_compatible(&target_ty, &value.ty)
                    });
                if replaces_reference_subtree || reference_field {
                    if !matches!(value.kind, HirExprKind::Borrow { .. }) {
                        self.lower_non_borrow_fields(value)?;
                    }
                    let old_loans: Vec<_> = self
                        .cfg
                        .holder_loans
                        .get(&binding)
                        .into_iter()
                        .flatten()
                        .filter(|(path, _)| path.starts_with(fields.as_slice()))
                        .map(|(_, loan)| *loan)
                        .collect();
                    let incoming_loans: HashSet<_> = self
                        .resolve_expr_loans(value)?
                        .into_iter()
                        .map(|(_, loan)| loan)
                        .collect();
                    // Construct and register RHS loans before releasing the old subtree. This
                    // preserves RHS evaluation order and lets the regular CFG conflict checks
                    // reject a conflicting borrow during replacement.
                    let replacement_value;
                    let loan_value = if reference_field {
                        let HirExprKind::Borrow { .. } = value.kind else {
                            return Err(galat_cfg(
                                "VUE-REF-022",
                                "penggantian reference field HIR harus membawa loan yang dapat dibuktikan",
                                value.span,
                            ));
                        };
                        let mut parent_ty = self.cfg.bindings[binding.0]
                            .ty
                            .clone()
                            .expect("binding memiliki tipe");
                        for index in &fields[..fields.len().saturating_sub(1)] {
                            let Type::Struct(name) = parent_ty else {
                                unreachable!()
                            };
                            parent_ty = self
                                .structs
                                .iter()
                                .find(|decl| decl.name == name)
                                .and_then(|decl| decl.fields.get(*index as usize))
                                .expect("path field telah divalidasi")
                                .ty
                                .clone();
                        }
                        let Type::Struct(name) = parent_ty else {
                            unreachable!()
                        };
                        replacement_value = HirExpr {
                            id: value.id,
                            ty: Type::Struct(name.clone()),
                            span: value.span,
                            kind: HirExprKind::Construct {
                                name,
                                fields: vec![(
                                    *fields.last().expect("field path nonempty"),
                                    value.clone(),
                                )],
                            },
                        };
                        &replacement_value
                    } else {
                        value
                    };
                    self.lower_value_loans(
                        loan_value,
                        binding,
                        fields[..fields.len().saturating_sub(usize::from(reference_field))]
                            .to_vec(),
                        stmt.span,
                    )?;
                    let mut ended = HashSet::new();
                    for old_loan in old_loans {
                        if ended.insert(old_loan)
                            && !incoming_loans.contains(&old_loan)
                            && !self.loan_is_held_outside_path(old_loan, binding, fields)
                        {
                            self.append(
                                InstructionKind::EndLoan {
                                    id: old_loan,
                                    explicit: false,
                                },
                                stmt.span,
                            );
                        }
                    }
                } else {
                    self.lower_expr(value)?;
                }
                let place = Place {
                    binding,
                    projections: fields
                        .iter()
                        .copied()
                        .map(place::Projection::Field)
                        .collect(),
                };
                self.append_access(
                    if reference_field {
                        InstructionKind::ReplaceReferenceField(binding)
                    } else {
                        InstructionKind::WritePlace(binding)
                    },
                    place,
                    stmt.span,
                );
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

#[cfg(test)]
mod projection_tests {
    use super::*;
    use crate::perify::InstructionKind;
    use vie_syntax::parse;

    #[test]
    fn hir_cfg_retains_nested_field_read_and_write_paths() {
        let source = r#"
struktur Titik { x: i32, y: i32 }
struktur Paket { titik: Titik, kode: i32 }
fungsi utama() hasil void {
    ubah paket: Paket = Paket { titik: Titik { x: 1, y: 2 }, kode: 7 }
    paket.titik.x = paket.titik.x + 1
    vout(paket.titik.x)
}
"#;
        let program = parse(source).expect("nested Struct source parses");
        let module = crate::compile(&program).expect("HIR analysis accepts disjoint field path");
        let function = module
            .hir
            .functions
            .iter()
            .find(|f| f.name == "utama")
            .unwrap();
        let cfg = build_cfg(function).unwrap();
        let projected = cfg
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter(|instruction| {
                instruction
                    .place
                    .as_ref()
                    .is_some_and(|place| !place.projections.is_empty())
            })
            .collect::<Vec<_>>();
        assert!(projected.iter().any(|instruction| instruction.kind
            == InstructionKind::WritePlace(instruction.place.as_ref().unwrap().binding)));
        assert!(projected.iter().any(|instruction| instruction.kind
            == InstructionKind::ReadPlace(instruction.place.as_ref().unwrap().binding)));
        assert!(projected.iter().all(|instruction| {
            instruction.place.as_ref().unwrap().projections
                == vec![place::Projection::Field(0), place::Projection::Field(0)]
        }));
    }
}
