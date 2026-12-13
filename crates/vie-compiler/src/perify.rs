//! CFG dan analisis aliran-maju ownership Perify untuk subset AST bootstrap.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

#[cfg(not(feature = "strict-hir"))]
use vie_syntax::{BinaryOp, Expr, Function, Stmt, StructDecl};
use vie_syntax::{Span, Type};

use crate::Diagnostic;
#[cfg(not(feature = "strict-hir"))]
use crate::Signature;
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
    #[allow(dead_code)]
    ty: Option<Type>,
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
    ReplaceReferenceField(BindingId),
    CreateSharedLoan(LoanId),
    CreateExclusiveLoan(LoanId),
    ReborrowPlace(LoanId),
    EndLoan { id: LoanId, explicit: bool },
}

#[derive(Clone, Debug)]
struct Instruction {
    kind: InstructionKind,
    span: Span,
    /// Jalur proyeksi field untuk akses; None berarti seluruh binding.
    place: Option<Place>,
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
    holder_loans: HashMap<BindingId, Vec<(Vec<u32>, LoanId)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusPindah {
    Hidup,
    Dipindah(Span),
    MungkinDipindah { pada: Span, melalui: JoinKind },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct StatusBlock {
    bindings: BTreeMap<BindingId, StatusPindah>,
    /// Status non-hidup untuk sub-place yang dipindahkan sebagian.
    /// Place yang tidak tercatat dianggap masih hidup.
    projections: BTreeMap<Place, StatusPindah>,
}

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
    structs: Vec<StructDecl>,
    signatures: HashMap<String, Signature>,
    binding_scope_depth: HashMap<BindingId, usize>,
    param_derived: HashSet<BindingId>,
}

#[cfg(all(test, not(feature = "strict-hir")))]
pub(super) fn analyze(function: &Function) -> Result<(), Diagnostic> {
    run_cfg(build_cfg(function)?)
}

#[cfg(not(feature = "strict-hir"))]
pub(super) fn analyze_with_layout(
    function: &Function,
    structs: &[StructDecl],
    signatures: &HashMap<String, Signature>,
) -> Result<(), Diagnostic> {
    run_cfg(build_cfg_with_layout(function, structs, signatures)?)
}

#[allow(dead_code)]
pub(crate) fn analyze_hir(function: &crate::hir::HirFunction) -> Result<(), Diagnostic> {
    analyze_hir_with_structs(function, &[])
}

pub(crate) fn analyze_hir_with_structs(
    function: &crate::hir::HirFunction,
    structs: &[vie_syntax::StructDecl],
) -> Result<(), Diagnostic> {
    analyze_hir_program(std::slice::from_ref(function), structs)
}

pub(crate) fn analyze_hir_program(
    functions: &[crate::hir::HirFunction],
    structs: &[vie_syntax::StructDecl],
) -> Result<(), Diagnostic> {
    let call_reference_origins = crate::hir::hir_call_reference_origins(functions, structs)?;
    for function in functions {
        run_cfg(hir::build_cfg_with_reference_origins(
            function,
            structs,
            &call_reference_origins,
        )?)?;
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg(not(feature = "strict-hir"))]
pub(super) struct ShadowAnalysis {
    pub accepted: bool,
    pub diagnostic: Option<(String, usize, usize)>,
    pub trace: Vec<String>,
    pub category: Option<&'static str>,
}

#[cfg(all(test, not(feature = "strict-hir")))]
pub(super) fn compare_ast_hir(
    ast: &Function,
    hir_function: &crate::hir::HirFunction,
) -> (ShadowAnalysis, ShadowAnalysis) {
    compare_ast_hir_with_layout(ast, hir_function, &[], &HashMap::new())
}

#[cfg(all(test, not(feature = "strict-hir")))]
pub(super) fn compare_ast_hir_with_layout(
    ast: &Function,
    hir_function: &crate::hir::HirFunction,
    structs: &[StructDecl],
    signatures: &HashMap<String, Signature>,
) -> (ShadowAnalysis, ShadowAnalysis) {
    let origins =
        crate::hir::hir_call_reference_origins(std::slice::from_ref(hir_function), structs);
    match origins {
        Ok(origins) => compare_ast_hir_with_layout_and_origins(
            ast,
            hir_function,
            structs,
            signatures,
            &origins,
        ),
        Err(error) => (
            build_cfg_with_layout(ast, structs, signatures)
                .map(summarize_cfg)
                .unwrap_or_else(|error| failed_summary(error, "AST analyzer defect")),
            failed_summary(error, "HIR analyzer defect"),
        ),
    }
}

#[cfg(not(feature = "strict-hir"))]
pub(super) fn compare_ast_hir_with_layout_and_origins(
    ast: &Function,
    hir_function: &crate::hir::HirFunction,
    structs: &[StructDecl],
    signatures: &HashMap<String, Signature>,
    origins: &crate::hir::HirCallReferenceOrigins,
) -> (ShadowAnalysis, ShadowAnalysis) {
    let ast_result = build_cfg_with_layout(ast, structs, signatures).map(summarize_cfg);
    let hir_result =
        hir::build_cfg_with_reference_origins(hir_function, structs, origins).map(summarize_cfg);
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
                    InstructionKind::ReadPlace(id) => format!(
                        "read:{}",
                        instruction
                            .place
                            .as_ref()
                            .map(|place| place_key(&cfg, place))
                            .unwrap_or_else(|| bind(id))
                    ),
                    InstructionKind::MovePlace(id) => format!(
                        "move:{}",
                        instruction
                            .place
                            .as_ref()
                            .map(|place| place_key(&cfg, place))
                            .unwrap_or_else(|| bind(id))
                    ),
                    InstructionKind::WritePlace(id)
                    | InstructionKind::ReplaceReferenceField(id) => {
                        let path = instruction
                            .place
                            .as_ref()
                            .map(|place| place_key(&cfg, place))
                            .unwrap_or_else(|| bind(id));
                        if matches!(instruction.kind, InstructionKind::ReplaceReferenceField(_)) {
                            format!("replace-reference-field:{path}")
                        } else {
                            format!("write:{path}")
                        }
                    }
                    InstructionKind::CreateSharedLoan(id) => format!("shared:{}", loan(id)),
                    InstructionKind::CreateExclusiveLoan(id) => format!("exclusive:{}", loan(id)),
                    InstructionKind::ReborrowPlace(id) => format!("reborrow:{}", loan(id)),
                    InstructionKind::EndLoan { id, explicit } => {
                        format!("end:{}:{explicit}", loan(id))
                    }
                }
            })
            .collect::<Vec<_>>();
        let status =
            |state: &Option<StatusBlock>| {
                let Some(state) = state else {
                    return "unreachable".to_owned();
                };
                let render = |value: StatusPindah| match value {
                    StatusPindah::Hidup => "live".to_owned(),
                    StatusPindah::Dipindah(span) => format!("moved@{}:{}", span.baris, span.kolom),
                    StatusPindah::MungkinDipindah { pada, melalui } => {
                        format!("maybe@{}:{}:{melalui:?}", pada.baris, pada.kolom)
                    }
                };
                let mut values = state
                    .bindings
                    .iter()
                    .map(|(id, value)| format!("{}={}", binding_key(&cfg, *id), render(*value)))
                    .collect::<Vec<_>>();
                values.extend(state.projections.iter().map(|(place, value)| {
                    format!("{}={}", place_key(&cfg, place), render(*value))
                }));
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
fn place_key(cfg: &ControlFlowGraph, place: &Place) -> String {
    let mut key = binding_key(cfg, place.binding);
    for projection in &place.projections {
        match projection {
            place::Projection::Field(index) => key.push_str(&format!(".f{index}")),
            place::Projection::TupleIndex(index) => key.push_str(&format!(".t{index}")),
            place::Projection::ConstantIndex(index) => key.push_str(&format!("[{index}]")),
            place::Projection::DynamicIndex(id) => key.push_str(&format!("[?{id}]")),
            place::Projection::Dereference(id) => key.push_str(&format!(".*{id}")),
        }
    }
    key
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

fn is_external_parameter_loan(cfg: &ControlFlowGraph, id: LoanId) -> bool {
    cfg.loans.get(id.0).is_some_and(|loan| {
        loan.parent.is_none() && cfg.parameter_bindings.contains(&loan.borrower)
    })
}

#[cfg(all(test, not(feature = "strict-hir")))]
fn build_cfg(function: &Function) -> Result<ControlFlowGraph, Diagnostic> {
    build_cfg_with_layout(function, &[], &HashMap::new())
}

#[cfg(not(feature = "strict-hir"))]
fn build_cfg_with_layout(
    function: &Function,
    structs: &[StructDecl],
    signatures: &HashMap<String, Signature>,
) -> Result<ControlFlowGraph, Diagnostic> {
    let mut pembentuk = PembentukCfg::new(structs, signatures);
    for parameter in &function.params {
        let id = pembentuk.declare(
            parameter.name.clone(),
            parameter.span,
            parameter.span,
            false,
            Some(parameter.ty.clone()),
        )?;
        pembentuk.cfg.parameter_bindings.push(id);
        if matches!(parameter.ty, Type::Reference { .. })
            || crate::contains_stored_reference(&parameter.ty, structs)
        {
            pembentuk.param_derived.insert(id);
        }
    }
    // Reference parameters enter a function as externally owned loans. Register each stored
    // reference at its own field path so AST and HIR CFGs agree on parameter provenance.
    let parameter_references: Vec<_> = function
        .params
        .iter()
        .enumerate()
        .flat_map(|(index, parameter)| {
            let binding = BindingId(index);
            crate::reference::collect_stored_references(&parameter.ty, structs)
                .into_iter()
                .map(move |reference| (binding, parameter.span, reference))
        })
        .collect();
    for (parameter, origin, reference) in parameter_references {
        let id = LoanId(pembentuk.cfg.loans.len());
        let owner = BindingId(pembentuk.cfg.bindings.len());
        pembentuk.cfg.bindings.push(Binding {
            id: owner,
            name: format!("$param_ref_{}_{}", parameter.0, id.0),
            declaration: origin,
            ty: Some(reference.referent.clone()),
        });
        pembentuk.cfg.parameter_bindings.push(owner);
        pembentuk.cfg.loans.push(Loan {
            id,
            owner,
            borrower: parameter,
            place: Place {
                binding: owner,
                projections: Vec::new(),
            },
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
            && matches!(function.params[parameter.0].ty, Type::Reference { .. })
        {
            pembentuk.cfg.borrower_loans.insert(parameter, id);
        } else {
            pembentuk
                .cfg
                .holder_loans
                .entry(parameter)
                .or_default()
                .push((reference.path, id));
        }
    }
    pembentuk.lower_statements(&function.body)?;
    pembentuk.finish()
}

#[cfg(not(feature = "strict-hir"))]
impl PembentukCfg {
    fn new(structs: &[StructDecl], signatures: &HashMap<String, Signature>) -> Self {
        let mut pembentuk = Self {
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
            kini: None,
            scopes: vec![HashMap::new()],
            loops: Vec::new(),
            structs: structs.to_vec(),
            signatures: signatures.clone(),
            binding_scope_depth: HashMap::new(),
            param_derived: HashSet::new(),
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
        ty: Option<Type>,
    ) -> Result<BindingId, Diagnostic> {
        let depth = self.scopes.len().saturating_sub(1);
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
            ty,
        });
        self.binding_scope_depth.insert(id, depth);
        current_scope.insert(name, id);
        if emit_instruction {
            self.append(Instruction {
                kind: InstructionKind::Declare(id),
                span: instruction_span,
                place: None,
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

    fn infer_expr_type(&self, expression: &Expr) -> Option<Type> {
        match expression {
            Expr::Int(value, _) => Some(if i32::try_from(*value).is_ok() {
                Type::I32
            } else {
                Type::I64
            }),
            Expr::Float(..) => Some(Type::F64),
            Expr::Text(..) => Some(Type::Text),
            Expr::Character(..) => Some(Type::Char),
            Expr::Bool(..) => Some(Type::Bool),
            Expr::Name(name, span) => self
                .resolve(name, *span)
                .ok()
                .and_then(|id| self.cfg.bindings[id.0].ty.clone()),
            Expr::Struct { name, .. } => Some(Type::Struct(name.clone())),
            Expr::Field { value, name, .. } => {
                let Type::Struct(struct_name) = self.infer_expr_type(value)? else {
                    return None;
                };
                let decl = self.structs.iter().find(|item| item.name == struct_name)?;
                decl.fields
                    .iter()
                    .find(|field| field.name == *name)
                    .map(|field| field.ty.clone())
            }
            Expr::Call(name, _, _) => self
                .signatures
                .get(name)
                .map(|signature| signature.result.clone()),
            Expr::Move { value, .. } | Expr::Borrow { value, .. } => self.infer_expr_type(value),
            Expr::Unary { op, value, .. } => match op {
                vie_syntax::UnaryOp::Not => Some(Type::Bool),
                vie_syntax::UnaryOp::Deref => match self.infer_expr_type(value)? {
                    Type::Reference { referent, .. } => Some(*referent),
                    _ => None,
                },
                vie_syntax::UnaryOp::Neg => self.infer_expr_type(value),
            },
            Expr::Binary { op, left, .. } => {
                if matches!(
                    *op,
                    BinaryOp::Eq
                        | BinaryOp::Ne
                        | BinaryOp::Lt
                        | BinaryOp::Le
                        | BinaryOp::Gt
                        | BinaryOp::Ge
                        | BinaryOp::And
                        | BinaryOp::Or
                ) {
                    Some(Type::Bool)
                } else {
                    self.infer_expr_type(left)
                }
            }
        }
    }

    fn projected_place(&self, expression: &Expr) -> Option<Place> {
        let mut fields = Vec::new();
        let mut cursor = expression;
        while let Expr::Field { value, name, .. } = cursor {
            fields.push(name.as_str());
            cursor = value.as_ref();
        }
        let Expr::Name(root, span) = cursor else {
            return None;
        };
        let binding = self.resolve(root, *span).ok()?;
        let mut ty = self.cfg.bindings[binding.0].ty.clone()?;
        let mut projections = Vec::with_capacity(fields.len());
        for name in fields.into_iter().rev() {
            let Type::Struct(struct_name) = ty else {
                return None;
            };
            let decl = self.structs.iter().find(|item| item.name == struct_name)?;
            let (index, field) = decl
                .fields
                .iter()
                .enumerate()
                .find(|(_, field)| field.name == name)?;
            projections.push(place::Projection::Field(index as u32));
            ty = field.ty.clone();
        }
        Some(Place {
            binding,
            projections,
        })
    }

    fn projected_assignment_place(
        &self,
        root: &str,
        fields: &[String],
        span: Span,
    ) -> Option<Place> {
        let binding = self.resolve(root, span).ok()?;
        let mut ty = self.cfg.bindings[binding.0].ty.clone()?;
        let mut projections = Vec::with_capacity(fields.len());
        for name in fields {
            let Type::Struct(struct_name) = ty else {
                return None;
            };
            let decl = self.structs.iter().find(|item| item.name == struct_name)?;
            let (index, field) = decl
                .fields
                .iter()
                .enumerate()
                .find(|(_, field)| field.name == *name)?;
            projections.push(place::Projection::Field(index as u32));
            ty = field.ty.clone();
        }
        Some(Place {
            binding,
            projections,
        })
    }

    fn projected_assignment_type(&self, root: &str, fields: &[String], span: Span) -> Option<Type> {
        let binding = self.resolve(root, span).ok()?;
        let mut ty = self.cfg.bindings[binding.0].ty.clone()?;
        for name in fields {
            let Type::Struct(struct_name) = ty else {
                return None;
            };
            let decl = self.structs.iter().find(|item| item.name == struct_name)?;
            ty = decl
                .fields
                .iter()
                .find(|field| field.name == *name)?
                .ty
                .clone();
        }
        Some(ty)
    }

    fn loan_is_held_outside_holder_path(
        &self,
        loan: LoanId,
        holder: BindingId,
        replaced_path: &[u32],
    ) -> bool {
        let in_borrowers = self
            .cfg
            .borrower_loans
            .iter()
            .any(|(alias, candidate)| *candidate == loan && *alias != holder);
        let in_holders = self.cfg.holder_loans.iter().any(|(alias, entries)| {
            entries.iter().any(|(path, candidate)| {
                *candidate == loan && (*alias != holder || !path.starts_with(replaced_path))
            })
        });
        in_borrowers || in_holders
    }

    fn end_holder_subtree_loans(&mut self, holder: BindingId, prefix: &[u32], span: Span) {
        let mut old_loans: Vec<_> = self
            .cfg
            .holder_loans
            .get(&holder)
            .into_iter()
            .flatten()
            .filter(|(path, _)| path.starts_with(prefix))
            .map(|(_, loan)| *loan)
            .collect();
        old_loans.sort_unstable_by_key(|loan| std::cmp::Reverse(loan.0));
        old_loans.dedup();
        for loan in old_loans {
            if !self.loan_is_held_outside_holder_path(loan, holder, prefix) {
                self.append(Instruction {
                    kind: InstructionKind::EndLoan {
                        id: loan,
                        explicit: false,
                    },
                    span,
                    place: None,
                });
            }
        }
    }

    fn append_access(&mut self, kind: InstructionKind, place: Place, span: Span) {
        self.append(Instruction {
            kind,
            span,
            place: Some(place),
        });
    }

    fn lower_expr(&mut self, expression: &Expr) -> Result<(), Diagnostic> {
        match expression {
            Expr::Name(name, span) => {
                let id = self.resolve(name, *span)?;
                self.append(Instruction {
                    kind: InstructionKind::ReadPlace(id),
                    span: *span,
                    place: None,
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
                if let Some(place) = self.projected_place(value) {
                    if place.projections.is_empty() {
                        self.append(Instruction {
                            kind: InstructionKind::MovePlace(place.binding),
                            span: *span,
                            place: None,
                        });
                    } else {
                        self.append_access(InstructionKind::MovePlace(place.binding), place, *span);
                    }
                } else {
                    return Err(galat_cfg(
                        "VUE-PERIFY-003",
                        "vlih saat ini hanya menerima binding atau field Struct yang teridentifikasi",
                        *span,
                    ));
                }
            }
            Expr::Struct { fields, .. } => {
                for (_, value) in fields {
                    self.lower_expr(value)?;
                }
            }
            Expr::Field { value, span, .. } => {
                if let Some(place) = self.projected_place(expression) {
                    self.append_access(InstructionKind::ReadPlace(place.binding), place, *span);
                } else {
                    self.lower_expr(value)?;
                }
            }
            Expr::Call(_, args, _) => {
                for arg in args {
                    if let Expr::Name(name, sp) = arg
                        && let Ok(id) = self.resolve(name, *sp)
                        && self
                            .cfg
                            .bindings
                            .get(id.0)
                            .and_then(|b| b.ty.as_ref())
                            .is_some_and(|ty| {
                                matches!(ty, Type::Struct(_))
                                    && crate::reference::has_exclusive_stored_reference(
                                        ty,
                                        &self.structs,
                                    )
                            })
                    {
                        self.append(Instruction {
                            kind: InstructionKind::MovePlace(id),
                            span: *sp,
                            place: None,
                        });
                    } else {
                        self.lower_expr(arg)?;
                    }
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

    fn loan_is_held_elsewhere(
        &self,
        loan: LoanId,
        excluding_binding: Option<BindingId>,
        dying: &HashSet<BindingId>,
    ) -> bool {
        let in_borrowers = self.cfg.borrower_loans.iter().any(|(alias, candidate)| {
            *candidate == loan && Some(*alias) != excluding_binding && !dying.contains(alias)
        });
        let in_holders = self.cfg.holder_loans.iter().any(|(alias, entries)| {
            Some(*alias) != excluding_binding
                && !dying.contains(alias)
                && entries.iter().any(|(_, candidate)| *candidate == loan)
        });
        in_borrowers || in_holders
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
            if let Some(loan) = self.cfg.borrower_loans.get(binding).copied()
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
        for (id, span) in endings.into_iter().rev() {
            self.append(Instruction {
                kind: InstructionKind::EndLoan {
                    id,
                    explicit: false,
                },
                span,
                place: None,
            });
        }
    }

    fn lower_non_borrow_fields(&mut self, value: &Expr) -> Result<(), Diagnostic> {
        match value {
            Expr::Struct { fields, .. } => {
                for (_, field_val) in fields {
                    match field_val {
                        Expr::Borrow { .. } => {}
                        Expr::Struct { .. } => self.lower_non_borrow_fields(field_val)?,
                        _ => self.lower_expr(field_val)?,
                    }
                }
            }
            _ => self.lower_expr(value)?,
        }
        Ok(())
    }

    fn resolve_expr_loans(&self, expr: &Expr) -> Vec<(Vec<u32>, LoanId)> {
        match expr {
            Expr::Name(name, span) => {
                if let Ok(id) = self.resolve(name, *span) {
                    if let Some(loan) = self.cfg.borrower_loans.get(&id).copied() {
                        return vec![(Vec::new(), loan)];
                    }
                    if let Some(entries) = self.cfg.holder_loans.get(&id) {
                        return entries.clone();
                    }
                }
                Vec::new()
            }
            Expr::Move { value, .. } => self.resolve_expr_loans(value),
            Expr::Field { .. } => {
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
                        return entries
                            .iter()
                            .filter_map(|(path, loan)| {
                                path.strip_prefix(prefix.as_slice())
                                    .map(|rest| (rest.to_vec(), *loan))
                            })
                            .collect();
                    }
                }
                Vec::new()
            }
            Expr::Call(_, args, _) => {
                let mut out = Vec::new();
                for arg in args {
                    for (subpath, loan) in self.resolve_expr_loans(arg) {
                        if !out.iter().any(|(p, l)| p == &subpath && l == &loan) {
                            out.push((subpath, loan));
                        }
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }

    fn expr_is_param_derived(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Name(name, span) => self
                .resolve(name, *span)
                .is_ok_and(|id| self.param_derived.contains(&id)),
            Expr::Move { value, .. } | Expr::Field { value, .. } => {
                self.expr_is_param_derived(value)
            }
            Expr::Unary {
                op: vie_syntax::UnaryOp::Deref,
                value,
                ..
            } => self.expr_is_param_derived(value),
            Expr::Borrow { value, .. } => {
                let mut cursor = value.as_ref();
                while let Expr::Field { value: inner, .. } = cursor {
                    cursor = inner;
                }
                matches!(
                    cursor,
                    Expr::Unary {
                        op: vie_syntax::UnaryOp::Deref,
                        value: target,
                        ..
                    } if self.expr_is_param_derived(target)
                )
            }
            Expr::Call(_, args, _) => args.iter().any(|a| self.expr_is_param_derived(a)),
            Expr::Struct { fields, .. } => {
                fields.iter().any(|(_, v)| self.expr_is_param_derived(v))
            }
            _ => false,
        }
    }

    fn lower_value_loans(
        &mut self,
        value: &Expr,
        holder: BindingId,
        prefix: Vec<u32>,
        span: Span,
    ) -> Result<(), Diagnostic> {
        match value {
            Expr::Struct {
                name: struct_name,
                fields,
                ..
            } => {
                let decl = self
                    .structs
                    .iter()
                    .find(|item| item.name == *struct_name)
                    .cloned()
                    .ok_or_else(|| {
                        galat_cfg(
                            "VUE-STRUCT-004",
                            format!("struktur '{struct_name}' tidak dikenal"),
                            span,
                        )
                    })?;
                for (field_name, field_expr) in fields {
                    let Some((field_idx, field_decl)) = decl
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == *field_name)
                    else {
                        continue;
                    };
                    let mut field_path = prefix.clone();
                    field_path.push(field_idx as u32);
                    match &field_decl.ty {
                        Type::Reference { kind: ref_kind, .. } => match field_expr {
                            Expr::Borrow {
                                mutable,
                                value: owner_expr,
                                span: borrow_span,
                            } => {
                                let Some(mut place) = self.projected_place(owner_expr) else {
                                    return Err(galat_cfg(
                                        "VUE-REF-022",
                                        "origin reference field harus berupa owner place yang dapat dibuktikan",
                                        *borrow_span,
                                    ));
                                };
                                let parent = self.cfg.borrower_loans.get(&place.binding).copied();
                                let owner = place.binding;
                                let owner_depth =
                                    self.binding_scope_depth.get(&owner).copied().unwrap_or(0);
                                let holder_depth =
                                    self.binding_scope_depth.get(&holder).copied().unwrap_or(0);
                                if owner_depth > holder_depth {
                                    return Err(galat_cfg(
                                        "VUE-REF-025",
                                        "reference field tidak boleh menunjuk owner dengan scope lebih pendek dari struct pemegang",
                                        *borrow_span,
                                    ));
                                }
                                if let Some(parent_id) = parent {
                                    let mut parent_place =
                                        self.cfg.loans[parent_id.0].place.clone();
                                    parent_place.projections.extend(place.projections);
                                    place = parent_place;
                                }
                                let loan_id = LoanId(self.cfg.loans.len());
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
                                        *borrow_span,
                                    ));
                                }
                                self.cfg.loans.push(Loan {
                                    id: loan_id,
                                    owner,
                                    borrower: holder,
                                    place,
                                    kind,
                                    origin: *borrow_span,
                                    parent,
                                    state: LoanState::Active,
                                });
                                self.cfg
                                    .holder_loans
                                    .entry(holder)
                                    .or_default()
                                    .push((field_path, loan_id));
                                self.append(Instruction {
                                    kind: if parent.is_some() {
                                        InstructionKind::ReborrowPlace(loan_id)
                                    } else if *mutable {
                                        InstructionKind::CreateExclusiveLoan(loan_id)
                                    } else {
                                        InstructionKind::CreateSharedLoan(loan_id)
                                    },
                                    span: *borrow_span,
                                    place: None,
                                });
                            }
                            other => {
                                if *ref_kind == vie_syntax::ReferenceKind::Exclusive
                                    && !matches!(other, Expr::Move { .. } | Expr::Call(..))
                                {
                                    return Err(galat_cfg(
                                        "VUE-REF-022",
                                        "exclusive reference field harus berasal dari vpinm, vlih, atau hasil call",
                                        span,
                                    ));
                                }
                                let loans = self.resolve_expr_loans(other);
                                if loans.is_empty() {
                                    if !self.expr_is_param_derived(other) {
                                        return Err(galat_cfg(
                                            "VUE-REF-022",
                                            "origin reference field tidak dapat dibuktikan",
                                            span,
                                        ));
                                    }
                                } else {
                                    for (_, parent_id) in loans {
                                        if matches!(other, Expr::Call(..)) {
                                            let parent_loan = self.cfg.loans[parent_id.0].clone();
                                            let loan_id = LoanId(self.cfg.loans.len());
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
                                                    span,
                                                ));
                                            }
                                            self.cfg.loans.push(Loan {
                                                id: loan_id,
                                                owner: parent_loan.owner,
                                                borrower: holder,
                                                place: parent_loan.place,
                                                kind,
                                                origin: span,
                                                parent: Some(parent_id),
                                                state: LoanState::Active,
                                            });
                                            self.cfg
                                                .holder_loans
                                                .entry(holder)
                                                .or_default()
                                                .push((field_path.clone(), loan_id));
                                            self.append(Instruction {
                                                kind: InstructionKind::ReborrowPlace(loan_id),
                                                span,
                                                place: None,
                                            });
                                        } else {
                                            self.cfg
                                                .holder_loans
                                                .entry(holder)
                                                .or_default()
                                                .push((field_path.clone(), parent_id));
                                        }
                                    }
                                }
                            }
                        },
                        Type::Struct(_)
                            if crate::contains_stored_reference(&field_decl.ty, &self.structs) =>
                        {
                            self.lower_value_loans(field_expr, holder, field_path, span)?;
                        }
                        _ => {}
                    }
                }
            }
            Expr::Move { value: moved, .. } => {
                let loans = self.resolve_expr_loans(value);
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
            Expr::Name(..) | Expr::Field { .. } => {
                let loans = self.resolve_expr_loans(value);
                let entry = self.cfg.holder_loans.entry(holder).or_default();
                for (subpath, loan_id) in loans {
                    let mut full_path = prefix.clone();
                    full_path.extend(subpath);
                    entry.push((full_path, loan_id));
                }
            }
            Expr::Call(callee, args, _) => {
                let Some(holder_ty) = self.cfg.bindings[holder.0].ty.clone() else {
                    return Ok(());
                };
                if let Some(sig) = self.signatures.get(callee).cloned()
                    && crate::contains_stored_reference(&sig.result, &self.structs)
                {
                    let stored_fields =
                        crate::reference::collect_stored_references(&holder_ty, &self.structs);
                    let mut arg_loans = Vec::new();
                    for arg in args {
                        for (_, loan) in self.resolve_expr_loans(arg) {
                            if !arg_loans.contains(&loan) {
                                arg_loans.push(loan);
                            }
                        }
                    }
                    let entry = self.cfg.holder_loans.entry(holder).or_default();
                    for field in stored_fields {
                        if field.path.starts_with(prefix.as_slice()) {
                            for loan_id in &arg_loans {
                                entry.push((field.path.clone(), *loan_id));
                            }
                        }
                    }
                } else {
                    for arg in args {
                        for (subpath, loan_id) in self.resolve_expr_loans(arg) {
                            let mut full_path = prefix.clone();
                            full_path.extend(subpath);
                            self.cfg
                                .holder_loans
                                .entry(holder)
                                .or_default()
                                .push((full_path, loan_id));
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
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
                name,
                ty,
                value,
                span,
                ..
            } => {
                if let Expr::Borrow {
                    mutable,
                    value,
                    span: borrow_span,
                } = value
                {
                    let Some(mut place) = self.projected_place(value) else {
                        return Err(galat_cfg(
                            "VUE-LOAN-002",
                            "borrow hanya menerima binding atau field Struct yang teridentifikasi",
                            *borrow_span,
                        ));
                    };
                    let owner = place.binding;
                    let parent = self.cfg.borrower_loans.get(&owner).copied();
                    let borrower_ty = self.infer_expr_type(value);
                    let borrower = self.declare(name.clone(), *span, *span, true, borrower_ty)?;
                    let id = LoanId(self.cfg.loans.len());
                    let kind = if *mutable {
                        BorrowKind::Exclusive
                    } else {
                        BorrowKind::Shared
                    };
                    if let Some(parent_id) = parent {
                        let mut parent_place = self.cfg.loans[parent_id.0].place.clone();
                        parent_place.projections.extend(place.projections);
                        place = parent_place;
                    }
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
                        place: None,
                    });
                } else {
                    self.lower_non_borrow_fields(value)?;
                    let inferred_ty = ty.clone().or_else(|| self.infer_expr_type(value));
                    let borrower =
                        self.declare(name.clone(), *span, *span, true, inferred_ty.clone())?;
                    let returned_origin = if let Expr::Call(name, args, _) = value {
                        self.signatures
                            .get(name)
                            .and_then(|signature| {
                                crate::reference::resolve_return_origin(
                                    &signature.result,
                                    &signature.params,
                                )
                            })
                            .and_then(|origin| args.get(origin.parameter_index))
                            .and_then(|argument| {
                                let loans = self.resolve_expr_loans(argument);
                                (loans.len() == 1).then(|| loans[0].1)
                            })
                    } else {
                        None
                    };
                    if let Some(parent_id) = returned_origin {
                        let parent_loan = self.cfg.loans[parent_id.0].clone();
                        let kind = match inferred_ty.as_ref() {
                            Some(Type::Reference { kind, .. })
                                if *kind == vie_syntax::ReferenceKind::Exclusive =>
                            {
                                BorrowKind::Exclusive
                            }
                            _ => BorrowKind::Shared,
                        };
                        let loan_id = LoanId(self.cfg.loans.len());
                        self.cfg.loans.push(Loan {
                            id: loan_id,
                            owner: parent_loan.owner,
                            borrower,
                            place: parent_loan.place,
                            kind,
                            origin: *span,
                            parent: Some(parent_id),
                            state: LoanState::Active,
                        });
                        self.cfg.borrower_loans.insert(borrower, loan_id);
                        self.append(Instruction {
                            kind: InstructionKind::ReborrowPlace(loan_id),
                            span: *span,
                            place: None,
                        });
                    }
                    let moved_origin = if let Expr::Move { value: inner, .. } = value {
                        match inner.as_ref() {
                            Expr::Name(name, span) => self.resolve(name, *span).ok(),
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(origin) = moved_origin
                        && let Some(loan) = self.cfg.borrower_loans.get(&origin).copied()
                    {
                        self.cfg.borrower_loans.insert(borrower, loan);
                    }
                    if self.expr_is_param_derived(value) {
                        self.param_derived.insert(borrower);
                    }
                    if inferred_ty
                        .as_ref()
                        .is_some_and(|t| crate::contains_stored_reference(t, &self.structs))
                    {
                        self.lower_value_loans(value, borrower, Vec::new(), *span)?;
                    }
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
                    place: None,
                });
            }
            Stmt::Assign { name, value, span } => {
                self.lower_non_borrow_fields(value)?;
                let id = self.resolve(name, *span)?;
                let is_struct_ref = self
                    .cfg
                    .bindings
                    .get(id.0)
                    .and_then(|b| b.ty.as_ref())
                    .is_some_and(|t| crate::contains_stored_reference(t, &self.structs));
                if is_struct_ref {
                    let old_loans = self.cfg.holder_loans.get(&id).cloned().unwrap_or_default();
                    let dying = HashSet::new();
                    for (_, old_loan) in &old_loans {
                        if !self.loan_is_held_elsewhere(*old_loan, Some(id), &dying) {
                            self.append(Instruction {
                                kind: InstructionKind::EndLoan {
                                    id: *old_loan,
                                    explicit: false,
                                },
                                span: *span,
                                place: None,
                            });
                        }
                    }
                    let same_depth = self.scopes.len().saturating_sub(1)
                        == self.binding_scope_depth.get(&id).copied().unwrap_or(0);
                    if same_depth {
                        self.cfg.holder_loans.remove(&id);
                    }
                    self.lower_value_loans(value, id, Vec::new(), *span)?;
                }
                self.append(Instruction {
                    kind: InstructionKind::WritePlace(id),
                    span: *span,
                    place: None,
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
            Stmt::AssignField {
                root,
                fields,
                value,
                span,
            } => {
                let binding = self.resolve(root, *span)?;
                let place = self.projected_assignment_place(root, fields, *span);
                let field_ty = self.projected_assignment_type(root, fields, *span);
                let replaces_reference_subtree = matches!(field_ty, Some(Type::Struct(_)))
                    && field_ty
                        .as_ref()
                        .is_some_and(|ty| crate::contains_stored_reference(ty, &self.structs))
                    && matches!(
                        value,
                        Expr::Struct { .. }
                            | Expr::Move { .. }
                            | Expr::Name(..)
                            | Expr::Field { .. }
                            | Expr::Call(..)
                    );
                let replaces_reference_field = matches!(field_ty, Some(Type::Reference { .. }))
                    && (matches!(value, Expr::Borrow { .. })
                        || !self.resolve_expr_loans(value).is_empty());
                if replaces_reference_subtree {
                    if let Some(place) = place {
                        self.lower_non_borrow_fields(value)?;
                        let prefix: Vec<u32> = place
                            .projections
                            .iter()
                            .filter_map(|projection| match projection {
                                place::Projection::Field(index) => Some(*index),
                                _ => None,
                            })
                            .collect();
                        self.end_holder_subtree_loans(binding, &prefix, *span);
                        self.lower_value_loans(value, binding, prefix, *span)?;
                        self.append_access(InstructionKind::WritePlace(binding), place, *span);
                    } else {
                        self.lower_expr(value)?;
                        self.append(Instruction {
                            kind: InstructionKind::WritePlace(binding),
                            span: *span,
                            place: None,
                        });
                    }
                } else if replaces_reference_field {
                    if let (Some(place), Some(field_name)) = (place, fields.last()) {
                        let parent_ty = self.projected_assignment_type(
                            root,
                            &fields[..fields.len().saturating_sub(1)],
                            *span,
                        );
                        if let Some(Type::Struct(parent_name)) = parent_ty {
                            let prefix: Vec<u32> = place
                                .projections
                                .iter()
                                .take(place.projections.len().saturating_sub(1))
                                .filter_map(|projection| match projection {
                                    place::Projection::Field(index) => Some(*index),
                                    _ => None,
                                })
                                .collect();
                            let full_path: Vec<u32> = place
                                .projections
                                .iter()
                                .filter_map(|projection| match projection {
                                    place::Projection::Field(index) => Some(*index),
                                    _ => None,
                                })
                                .collect();
                            self.end_holder_subtree_loans(binding, &full_path, *span);
                            if !matches!(value, Expr::Borrow { .. }) {
                                self.lower_non_borrow_fields(value)?;
                            }
                            let replacement = Expr::Struct {
                                name: parent_name,
                                fields: vec![(field_name.clone(), value.clone())],
                                span: *span,
                            };
                            self.lower_value_loans(&replacement, binding, prefix, *span)?;
                            self.append_access(
                                InstructionKind::ReplaceReferenceField(binding),
                                place,
                                *span,
                            );
                        } else {
                            self.lower_expr(value)?;
                            self.append_access(InstructionKind::WritePlace(binding), place, *span);
                        }
                    } else {
                        self.lower_expr(value)?;
                        self.append(Instruction {
                            kind: InstructionKind::WritePlace(binding),
                            span: *span,
                            place: None,
                        });
                    }
                } else {
                    self.lower_expr(value)?;
                    if let Some(place) = place {
                        self.append_access(InstructionKind::WritePlace(binding), place, *span);
                    } else {
                        self.append(Instruction {
                            kind: InstructionKind::WritePlace(binding),
                            span: *span,
                            place: None,
                        });
                    }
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
            || (cfg.borrower_loans.get(&loan.borrower) != Some(&loan.id)
                && !matches!(
                    cfg.bindings[loan.borrower.0].ty.as_ref(),
                    Some(Type::Struct(_))
                ))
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
            if let Some(place) = &instruction.place {
                let access_binding = match instruction.kind {
                    InstructionKind::ReadPlace(id)
                    | InstructionKind::MovePlace(id)
                    | InstructionKind::WritePlace(id)
                    | InstructionKind::ReplaceReferenceField(id) => Some(id),
                    _ => None,
                };
                if place.binding.0 >= cfg.bindings.len() || access_binding != Some(place.binding) {
                    return Err(galat_cfg(
                        "VUE-CFG-027",
                        "place projection tidak cocok dengan binding event CFG",
                        instruction.span,
                    ));
                }
            }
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
    let mut merged = StatusBlock::default();
    for source in &sources {
        for (id, state) in &source.bindings {
            merged
                .bindings
                .entry(*id)
                .and_modify(|prior| {
                    *prior = join_status(*prior, *state, cfg.blocks[block.0].join_kind)
                })
                .or_insert(*state);
        }
    }

    // Projection absent on a predecessor means that projection was not moved
    // on that path, so it participates in the join as Hidup.
    let projection_keys: BTreeSet<Place> = sources
        .iter()
        .flat_map(|source| source.projections.keys().cloned())
        .collect();
    for place in projection_keys {
        let mut states = sources.iter().map(|source| {
            source
                .projections
                .get(&place)
                .copied()
                .unwrap_or(StatusPindah::Hidup)
        });
        let Some(first) = states.next() else { continue };
        let joined = states.fold(first, |left, right| {
            join_status(left, right, cfg.blocks[block.0].join_kind)
        });
        if joined != StatusPindah::Hidup {
            merged.projections.insert(place, joined);
        }
    }
    Some(merged)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlaceRelation {
    Equal,
    MovedAncestor,
    AccessAncestor,
    Disjoint,
    Unknown,
}

/// Relasi ini hanya menganggap indeks field/tuple/array-konstan yang berbeda
/// sebagai disjoint. Indeks dinamis dan dereference tetap konservatif.
fn place_relation(moved: &Place, access: &Place) -> PlaceRelation {
    if moved.binding != access.binding {
        return PlaceRelation::Disjoint;
    }
    for (left, right) in moved.projections.iter().zip(&access.projections) {
        if left == right {
            continue;
        }
        return match (left, right) {
            (place::Projection::Field(a), place::Projection::Field(b)) if a != b => {
                PlaceRelation::Disjoint
            }
            (place::Projection::TupleIndex(a), place::Projection::TupleIndex(b)) if a != b => {
                PlaceRelation::Disjoint
            }
            (place::Projection::ConstantIndex(a), place::Projection::ConstantIndex(b))
                if a != b =>
            {
                PlaceRelation::Disjoint
            }
            _ => PlaceRelation::Unknown,
        };
    }
    match moved.projections.len().cmp(&access.projections.len()) {
        std::cmp::Ordering::Equal => PlaceRelation::Equal,
        std::cmp::Ordering::Less => PlaceRelation::MovedAncestor,
        std::cmp::Ordering::Greater => PlaceRelation::AccessAncestor,
    }
}

fn root_place(binding: BindingId) -> Place {
    Place {
        binding,
        projections: Vec::new(),
    }
}

fn ownership_problem(
    state: &StatusBlock,
    binding: BindingId,
    access: &Place,
    kind: InstructionKind,
) -> Option<(Place, StatusPindah, bool)> {
    let is_write = matches!(
        kind,
        InstructionKind::WritePlace(_) | InstructionKind::ReplaceReferenceField(_)
    );
    let is_root_write = is_write && access.projections.is_empty();

    if let Some(status) = state.bindings.get(&binding).copied()
        && status != StatusPindah::Hidup
    {
        return Some((root_place(binding), status, false));
    }
    if is_root_write {
        // A whole-value assignment restores all partial field moves, but does
        // not silently revive a binding that was moved as a whole.
        return None;
    }

    for (moved, status) in &state.projections {
        if moved.binding != binding {
            continue;
        }
        match place_relation(moved, access) {
            PlaceRelation::Disjoint => continue,
            PlaceRelation::MovedAncestor | PlaceRelation::Equal => {
                if is_write && matches!(place_relation(moved, access), PlaceRelation::Equal) {
                    continue;
                }
                return Some((moved.clone(), *status, false));
            }
            PlaceRelation::AccessAncestor => {
                // Writing the complete parent place reinitializes all of its
                // moved descendants. Reading/moving the parent is still partial.
                if is_write {
                    continue;
                }
                return Some((moved.clone(), *status, true));
            }
            PlaceRelation::Unknown => return Some((moved.clone(), *status, true)),
        }
    }
    None
}

fn apply_ownership_access(
    state: &mut StatusBlock,
    binding: BindingId,
    access: &Place,
    kind: InstructionKind,
    span: Span,
) {
    if ownership_problem(state, binding, access, kind).is_some() {
        return;
    }
    match kind {
        InstructionKind::MovePlace(_) => {
            if access.projections.is_empty() {
                state.bindings.insert(binding, StatusPindah::Dipindah(span));
                state
                    .projections
                    .retain(|place, _| place.binding != binding);
            } else {
                state
                    .projections
                    .insert(access.clone(), StatusPindah::Dipindah(span));
            }
        }
        InstructionKind::WritePlace(_) | InstructionKind::ReplaceReferenceField(_) => {
            if access.projections.is_empty() {
                state.bindings.insert(binding, StatusPindah::Hidup);
                state
                    .projections
                    .retain(|place, _| place.binding != binding);
            } else {
                state.projections.retain(|moved, _| {
                    moved.binding != binding
                        || !matches!(
                            place_relation(access, moved),
                            PlaceRelation::Equal | PlaceRelation::MovedAncestor
                        )
                });
            }
        }
        _ => {}
    }
}

fn transfer_block(block: &BasicBlock, input: &StatusBlock) -> StatusBlock {
    let mut state = input.clone();
    for instruction in &block.instructions {
        match instruction.kind {
            InstructionKind::Declare(id) => {
                state.bindings.insert(id, StatusPindah::Hidup);
                state.projections.retain(|place, _| place.binding != id);
            }
            InstructionKind::ReadPlace(id)
            | InstructionKind::MovePlace(id)
            | InstructionKind::WritePlace(id)
            | InstructionKind::ReplaceReferenceField(id) => {
                // CFG events for a binding outside its live declaration state are
                // not ownership transitions. Well-formed production CFGs resolve
                // declarations before emitting accesses; this guard also keeps the
                // transfer function conservative on malformed/unreachable test CFGs.
                if !state.bindings.contains_key(&id) {
                    continue;
                }
                let access = instruction.place.clone().unwrap_or_else(|| root_place(id));
                apply_ownership_access(&mut state, id, &access, instruction.kind, instruction.span);
            }
            InstructionKind::CreateSharedLoan(_)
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
    let mut initial = StatusBlock::default();
    for id in &cfg.parameter_bindings {
        initial.bindings.insert(*id, StatusPindah::Hidup);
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
type HeldPathSet = std::collections::BTreeSet<(BindingId, Vec<u32>)>;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct LoanFlow {
    maybe_active: LoanSet,
    definitely_active: LoanSet,
    definitely_held: HeldPathSet,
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
        joined
            .definitely_held
            .retain(|held| state.definitely_held.contains(held));
    }
    Some(joined)
}

fn update_held_on_create(cfg: &ControlFlowGraph, id: LoanId, definitely_held: &mut HeldPathSet) {
    for (holder, entries) in &cfg.holder_loans {
        for (path, loan) in entries {
            if *loan == id {
                definitely_held.insert((*holder, path.clone()));
            }
        }
    }
}

fn update_held_on_end(
    cfg: &ControlFlowGraph,
    id: LoanId,
    definitely_active: &LoanSet,
    definitely_held: &mut HeldPathSet,
) {
    for (holder, entries) in &cfg.holder_loans {
        for (path, loan) in entries {
            if *loan == id {
                let still_held = entries
                    .iter()
                    .any(|(p, other)| p == path && definitely_active.contains(other));
                if !still_held {
                    definitely_held.remove(&(*holder, path.clone()));
                }
            }
        }
    }
}

fn transfer_loan_block(cfg: &ControlFlowGraph, block: &BasicBlock, input: &LoanFlow) -> LoanFlow {
    let mut state = input.clone();
    for instruction in &block.instructions {
        match instruction.kind {
            InstructionKind::CreateSharedLoan(id)
            | InstructionKind::CreateExclusiveLoan(id)
            | InstructionKind::ReborrowPlace(id) => {
                state.maybe_active.insert(id);
                state.definitely_active.insert(id);
                update_held_on_create(cfg, id, &mut state.definitely_held);
            }
            InstructionKind::EndLoan { id, .. } => {
                state.maybe_active.remove(&id);
                state.definitely_active.remove(&id);
                update_held_on_end(
                    cfg,
                    id,
                    &state.definitely_active,
                    &mut state.definitely_held,
                );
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
    let mut initial = LoanFlow::default();
    for loan in &cfg.loans {
        if is_external_parameter_loan(cfg, loan.id) {
            initial.maybe_active.insert(loan.id);
            initial.definitely_active.insert(loan.id);
            update_held_on_create(cfg, loan.id, &mut initial.definitely_held);
        }
    }
    incoming[cfg.entry.0] = Some(initial);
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
        let output = transfer_loan_block(cfg, &cfg.blocks[id.0], input);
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
        if transfer_loan_block(cfg, block, input) != *output {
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

fn layout_facts_for_cfg(cfg: &ControlFlowGraph) -> LayoutFacts {
    // CFG places are emitted only after AST/HIR type checking resolves each field
    // name/index. Pair paths seen in this graph to record field siblings at the
    // same typed parent; unknown or dynamic projections remain conservative.
    let mut places: Vec<Place> = cfg.loans.iter().map(|loan| loan.place.clone()).collect();
    places.extend(cfg.blocks.iter().flat_map(|block| {
        block
            .instructions
            .iter()
            .filter_map(|instruction| instruction.place.clone())
    }));
    let mut facts = LayoutFacts::default();
    for left in &places {
        for right in &places {
            if left.binding != right.binding {
                continue;
            }
            for (depth, (a, b)) in left.projections.iter().zip(&right.projections).enumerate() {
                if left.projections[..depth] != right.projections[..depth] {
                    break;
                }
                if let (place::Projection::Field(a), place::Projection::Field(b)) = (a, b)
                    && a != b
                {
                    facts.prove_disjoint_fields(
                        &Place {
                            binding: left.binding,
                            projections: left.projections[..depth].to_vec(),
                        },
                        *a,
                        *b,
                    );
                }
                if a != b {
                    break;
                }
            }
        }
    }
    facts
}

fn diagnostics_loans(cfg: &ControlFlowGraph, incoming: &[Option<LoanFlow>]) -> Vec<Diagnostic> {
    let facts = layout_facts_for_cfg(cfg);
    let mut errors = Vec::new();
    let mut ordered: Vec<&BasicBlock> = cfg.blocks.iter().collect();
    ordered.sort_by_key(|block| block.id);
    for block in ordered {
        let Some(input) = incoming[block.id.0].as_ref() else {
            continue;
        };
        let mut active = input.maybe_active.clone();
        let mut definite = input.definitely_active.clone();
        let mut definitely_held = input.definitely_held.clone();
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
                    update_held_on_create(cfg, id, &mut definitely_held);
                }
                InstructionKind::EndLoan { id, explicit } => {
                    let has_active_child = active
                        .iter()
                        .any(|child_id| cfg.loans[child_id.0].parent == Some(id));
                    let held_by_struct_field = cfg.holder_loans.iter().any(|(holder, entries)| {
                        *holder != cfg.loans[id.0].borrower
                            && entries.iter().any(|(path, held_loan)| {
                                *held_loan == id
                                    && definitely_held.contains(&(*holder, path.clone()))
                            })
                    });
                    let was_definite = definite.remove(&id);
                    if explicit && (has_active_child || held_by_struct_field) {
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
                    update_held_on_end(cfg, id, &definite, &mut definitely_held);
                }
                InstructionKind::ReadPlace(binding)
                | InstructionKind::WritePlace(binding)
                | InstructionKind::ReplaceReferenceField(binding)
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
                        } else if matches!(instruction.kind, InstructionKind::MovePlace(_))
                            && !matches!(cfg.bindings[binding.0].ty.as_ref(), Some(Type::Struct(_)))
                        {
                            report(
                                "VUE-LOAN-014",
                                format!(
                                    "memindahkan borrower aktif ditolak; loan dibuat di {}:{}",
                                    loan.origin.baris, loan.origin.kolom
                                ),
                            );
                        }
                    } else {
                        if let Some(entries) = cfg.holder_loans.get(&binding) {
                            let proj_path: Option<Vec<u32>> =
                                instruction.place.as_ref().map(|place| {
                                    place
                                        .projections
                                        .iter()
                                        .filter_map(|p| match p {
                                            place::Projection::Field(idx) => Some(*idx),
                                            _ => None,
                                        })
                                        .collect()
                                });
                            let is_whole_overwrite =
                                matches!(instruction.kind, InstructionKind::WritePlace(_))
                                    && proj_path.is_none();
                            if !is_whole_overwrite {
                                for (field_path, id) in entries {
                                    let matches_path = match &proj_path {
                                        None => true,
                                        Some(p) => {
                                            field_path.starts_with(p.as_slice())
                                                || p.starts_with(field_path.as_slice())
                                        }
                                    };
                                    if !matches_path {
                                        continue;
                                    }
                                    let loan = &cfg.loans[id.0];
                                    if !definite.contains(id)
                                        && !definitely_held.contains(&(binding, field_path.clone()))
                                    {
                                        report(
                                            "VUE-LOAN-012",
                                            format!(
                                                "penggunaan borrower setelah loan berakhir atau tidak aktif; loan dibuat di {}:{}",
                                                loan.origin.baris, loan.origin.kolom
                                            ),
                                        );
                                    } else if active.contains(id)
                                        && active.iter().any(|child| {
                                            let child_loan = &cfg.loans[child.0];
                                            child_loan.parent == Some(*id)
                                                && (loan.kind == BorrowKind::Exclusive
                                                    || child_loan.kind == BorrowKind::Exclusive)
                                        })
                                    {
                                        report(
                                            "VUE-LOAN-020",
                                            format!(
                                                "parent loan sedang ditangguhkan oleh child; parent dibuat di {}:{}",
                                                loan.origin.baris, loan.origin.kolom
                                            ),
                                        );
                                    } else if active.contains(id)
                                        && matches!(
                                            instruction.kind,
                                            InstructionKind::WritePlace(_)
                                        )
                                        && proj_path.as_deref() == Some(field_path.as_slice())
                                        && loan.kind != BorrowKind::Exclusive
                                    {
                                        report(
                                            "VUE-LOAN-013",
                                            format!(
                                                "write melalui shared loan ditolak; loan dibuat di {}:{}",
                                                loan.origin.baris, loan.origin.kolom
                                            ),
                                        );
                                    }
                                }
                            }
                        }
                        let access_place = instruction.place.clone().unwrap_or(Place {
                            binding,
                            projections: Vec::new(),
                        });
                        for id in &active {
                            let loan = &cfg.loans[id.0];
                            if matches!(
                                overlap(&access_place, &loan.place, &facts),
                                Overlap::Disjoint
                            ) {
                                continue;
                            }
                            let conflict = match instruction.kind {
                                InstructionKind::ReadPlace(_) => loan.kind == BorrowKind::Exclusive,
                                InstructionKind::WritePlace(_)
                                | InstructionKind::ReplaceReferenceField(_)
                                | InstructionKind::MovePlace(_) => true,
                                _ => false,
                            };
                            if conflict {
                                let action = match instruction.kind {
                                    InstructionKind::ReadPlace(_) => "read",
                                    InstructionKind::WritePlace(_) => "write",
                                    InstructionKind::ReplaceReferenceField(_) => {
                                        "replace reference field"
                                    }
                                    _ => "move",
                                };
                                report(
                                    "VUE-LOAN-015",
                                    format!(
                                        "{action} owner konflik dengan {:?} loan pada place {:?}; borrow di {}:{}, akses di {}:{}",
                                        loan.kind,
                                        overlap(&access_place, &loan.place, &facts),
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
                    state.bindings.insert(id, StatusPindah::Hidup);
                    state.projections.retain(|place, _| place.binding != id);
                }
                InstructionKind::ReadPlace(id)
                | InstructionKind::MovePlace(id)
                | InstructionKind::WritePlace(id)
                | InstructionKind::ReplaceReferenceField(id) => {
                    let access = instruction.place.clone().unwrap_or_else(|| root_place(id));
                    if let Some((moved, status, partial)) =
                        ownership_problem(&state, id, &access, instruction.kind)
                    {
                        if moved.projections.is_empty() {
                            errors.push(diagnostic_for_status(cfg, id, status, instruction.span));
                        } else {
                            errors.push(diagnostic_for_projection(
                                cfg,
                                id,
                                &moved,
                                status,
                                partial,
                                instruction.span,
                            ));
                        }
                    } else {
                        apply_ownership_access(
                            &mut state,
                            id,
                            &access,
                            instruction.kind,
                            instruction.span,
                        );
                    }
                }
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
                    let access = root_place(loan.owner);
                    if let Some((moved, status, partial)) = ownership_problem(
                        &state,
                        loan.owner,
                        &access,
                        InstructionKind::ReadPlace(loan.owner),
                    ) {
                        if moved.projections.is_empty() {
                            errors.push(diagnostic_for_status(
                                cfg,
                                loan.owner,
                                status,
                                instruction.span,
                            ));
                        } else {
                            errors.push(diagnostic_for_projection(
                                cfg,
                                loan.owner,
                                &moved,
                                status,
                                partial,
                                instruction.span,
                            ));
                        }
                    }
                }
                InstructionKind::EndLoan { .. } => {}
            }
        }
    }
    errors.sort_by_key(|error| (error.baris, error.kolom, error.kode));
    errors
}

fn diagnostic_for_projection(
    cfg: &ControlFlowGraph,
    id: BindingId,
    moved: &Place,
    status: StatusPindah,
    partial: bool,
    use_span: Span,
) -> Diagnostic {
    let binding = &cfg.bindings[id.0];
    let state = match status {
        StatusPindah::Dipindah(at) => format!("dipindahkan di {}:{}", at.baris, at.kolom),
        StatusPindah::MungkinDipindah { pada, melalui } => {
            format!(
                "mungkin dipindahkan di {}:{} melalui {:?}",
                pada.baris, pada.kolom, melalui
            )
        }
        StatusPindah::Hidup => unreachable!(),
    };
    let reason = if partial {
        "tidak dapat diakses karena mencakup field yang sudah dipindahkan"
    } else {
        "field sudah dipindahkan dan tidak dapat diakses"
    };
    galat_perify(
        "VUE-PERIFY-005",
        format!(
            "{} pada '{}' {reason}; proyeksi {:?}, {state}",
            if partial { "nilai" } else { "field" },
            binding.name,
            moved.projections,
        ),
        use_span,
    )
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

    #[test]
    fn ast_and_hir_cfgs_preserve_nested_field_access_paths() {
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
        let signatures = crate::signatures(&program).expect("function signatures validate");
        let module = crate::compile(&program).expect("AST and HIR Perify accept field accesses");
        let source_function = &program.functions[0];
        let hir_function = &module.hir.functions[0];
        let (ast, hir) = compare_ast_hir_with_layout(
            source_function,
            hir_function,
            &program.structs,
            &signatures,
        );
        assert!(ast.accepted, "AST Perify: {:?}", ast.diagnostic);
        assert!(hir.accepted, "HIR Perify: {:?}", hir.diagnostic);
        assert_eq!(ast.trace, hir.trace, "AST/HIR place event paths must match");
        let events = ast.trace.join("\n");
        assert!(events.contains("write:paket@"));
        assert!(
            events.contains(".f0.f0"),
            "nested projection path retained: {events}"
        );
        assert!(events.contains("read:paket@"));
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
    fn projected_move_keeps_siblings_live_and_write_reinitializes_place() {
        let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    ubah pasangan: Pasangan = Pasangan { kiri: 1, kanan: 2 }
    buat kiri = vlih pasangan.kiri
    vout(pasangan.kanan)
    pasangan.kiri = 9
    vout(pasangan.kiri)
    vout(pasangan.kanan)
}
"#;
        let program = parse(source).unwrap();
        let module =
            crate::compile(&program).expect("partial move is accepted after reinitialization");
        let (ast, hir) = compare_ast_hir_with_layout(
            program
                .functions
                .iter()
                .find(|f| f.name == "utama")
                .unwrap(),
            module
                .hir
                .functions
                .iter()
                .find(|f| f.name == "utama")
                .unwrap(),
            &program.structs,
            &HashMap::new(),
        );
        assert!(ast.accepted && hir.accepted);
        assert_eq!(ast.trace, hir.trace);
    }

    #[test]
    fn projected_move_branch_join_tracks_maybe_moved_field_only() {
        let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    ubah pasangan: Pasangan = Pasangan { kiri: 1, kanan: 2 }
    jika benar {
        buat kiri = vlih pasangan.kiri
    } jika tidak {}
    vout(pasangan.kanan)
    pasangan.kiri = 8
    vout(pasangan.kiri)
}
"#;
        let program = parse(source).unwrap();
        let module = crate::compile(&program)
            .expect("sibling access and unconditional reinitialization are valid after join");
        let (ast, hir) = compare_ast_hir_with_layout(
            program
                .functions
                .iter()
                .find(|f| f.name == "utama")
                .unwrap(),
            module
                .hir
                .functions
                .iter()
                .find(|f| f.name == "utama")
                .unwrap(),
            &program.structs,
            &HashMap::new(),
        );
        assert!(ast.accepted && hir.accepted);
        assert_eq!(ast.trace, hir.trace);
        assert!(ast.trace.iter().any(|line| line.contains("maybe@")));
    }

    #[test]
    fn projected_move_rejects_aggregate_read_until_reinitialized() {
        let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi jumlah(nilai: Pasangan) hasil i32 {
    kembalikan nilai.kiri + nilai.kanan
}
fungsi utama() hasil void {
    ubah pasangan: Pasangan = Pasangan { kiri: 1, kanan: 2 }
    buat kiri = vlih pasangan.kiri
    vout(jumlah(pasangan))
}
"#;
        let program = parse(source).unwrap();
        let error =
            crate::compile(&program).expect_err("whole Struct access after partial move must fail");
        assert_eq!(error.kode, "VUE-PERIFY-005");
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
                    place: None,
                },
                Instruction {
                    kind: InstructionKind::MovePlace(id),
                    span: span(2),
                    place: None,
                },
            ],
            terminator: Some(Terminator::Exit),
            successors: Vec::new(),
            predecessors: Vec::new(),
            join_kind: None,
        };
        let result = transfer_block(&block, &StatusBlock::default());
        assert_eq!(
            result.bindings.get(&id),
            Some(&StatusPindah::Dipindah(span(2)))
        );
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
            solution.masuk[header.id.0]
                .as_ref()
                .unwrap()
                .bindings
                .get(&id),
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
