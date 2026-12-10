//! HIR bertipe yang terpisah dari AST parser.
use crate::{Diagnostic, Signature, diag};
use std::collections::{HashMap, HashSet};
use vie_syntax::{BinaryOp, Expr, Function, Param, Program, Span, Stmt, Type, UnaryOp};

pub type NodeId = u32;
pub type BindingId = u32;
pub type HirLoanId = u32;
#[derive(Clone, Debug, PartialEq)]
pub struct HirModule {
    pub id: NodeId,
    pub modul: Option<String>,
    pub imports: Vec<String>,
    pub functions: Vec<HirFunction>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HirFunction {
    pub id: NodeId,
    pub name: String,
    pub params: Vec<HirBinding>,
    pub result: Type,
    pub body: HirBlock,
    pub span: Span,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HirBinding {
    pub id: BindingId,
    pub name: String,
    pub ty: Type,
    pub mutable: bool,
    /// Identitas loan eksplisit yang ditetapkan saat lowering untuk binding borrower.
    pub loan_id: Option<HirLoanId>,
    pub span: Span,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HirBlock {
    pub id: NodeId,
    pub statements: Vec<HirStmt>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HirStmt {
    pub id: NodeId,
    pub span: Span,
    pub kind: HirStmtKind,
}
#[derive(Clone, Debug, PartialEq)]
pub enum HirStmtKind {
    Let {
        binding: HirBinding,
        value: HirExpr,
    },
    Assign {
        target: BindingId,
        value: HirExpr,
    },
    Return(Option<HirExpr>),
    Print(HirExpr),
    PrintErr(HirExpr),
    If {
        cond: HirExpr,
        yes: HirBlock,
        no: HirBlock,
    },
    Loop {
        cond: HirExpr,
        body: HirBlock,
    },
    Break,
    Continue,
    EndBorrow {
        binding: BindingId,
    },
    LibraryCall {
        module: String,
        operation: String,
        args: Vec<HirExpr>,
    },
    Expr(HirExpr),
}
#[derive(Clone, Debug, PartialEq)]
pub struct HirExpr {
    pub id: NodeId,
    pub ty: Type,
    pub span: Span,
    pub kind: HirExprKind,
}
#[derive(Clone, Debug, PartialEq)]
pub enum HirExprKind {
    Int(i64),
    Float(f64),
    Text(String),
    Character(char),
    Bool(bool),
    Local(BindingId),
    Call {
        name: String,
        args: Vec<HirExpr>,
    },
    Unary {
        op: UnaryOp,
        value: Box<HirExpr>,
    },
    Move(Box<HirExpr>),
    Borrow {
        mutable: bool,
        value: Box<HirExpr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<HirExpr>,
        right: Box<HirExpr>,
    },
}
#[derive(Default)]
struct Ids {
    node: NodeId,
    binding: BindingId,
    loan: HirLoanId,
}
impl Ids {
    fn node(&mut self) -> NodeId {
        let n = self.node;
        self.node += 1;
        n
    }
    fn binding(&mut self) -> BindingId {
        let n = self.binding;
        self.binding += 1;
        n
    }
    fn loan(&mut self) -> HirLoanId {
        let n = self.loan;
        self.loan += 1;
        n
    }
}
type Scopes = Vec<HashMap<String, HirBinding>>;
fn lookup(scopes: &Scopes, name: &str, span: Span) -> Result<HirBinding, Diagnostic> {
    scopes
        .iter()
        .rev()
        .find_map(|s| s.get(name))
        .cloned()
        .ok_or_else(|| {
            diag(
                "VUE-HIR-001",
                format!("binding '{name}' tidak ditemukan saat lowering HIR"),
                span,
            )
        })
}

/// Lowering deterministik untuk AST yang sudah lolos analisis semantic dan Perify.
pub fn lower(p: &Program, sigs: &HashMap<String, Signature>) -> Result<HirModule, Diagnostic> {
    let mut ids = Ids::default();
    let id = ids.node();
    let mut functions = Vec::new();
    for f in &p.functions {
        let fid = ids.node();
        ids.loan = 0;
        let mut scopes = vec![HashMap::new()];
        let params = f
            .params
            .iter()
            .map(|p| {
                let b = HirBinding {
                    id: ids.binding(),
                    name: p.name.clone(),
                    ty: p.ty.clone(),
                    mutable: true,
                    loan_id: None,
                    span: p.span,
                };
                scopes[0].insert(p.name.clone(), b.clone());
                b
            })
            .collect();
        let body = lower_block(&f.body, &mut scopes, sigs, &mut ids, false)?;
        functions.push(HirFunction {
            id: fid,
            name: f.name.clone(),
            params,
            result: f.result.clone(),
            body,
            span: f.span,
        });
    }
    Ok(HirModule {
        id,
        modul: p.modul.clone(),
        imports: p.imports.clone(),
        functions,
    })
}
fn lower_block(
    body: &[Stmt],
    scopes: &mut Scopes,
    sigs: &HashMap<String, Signature>,
    ids: &mut Ids,
    nested: bool,
) -> Result<HirBlock, Diagnostic> {
    if nested {
        scopes.push(HashMap::new())
    }
    let id = ids.node();
    let mut statements = Vec::new();
    for s in body {
        let sid = ids.node();
        let (span, kind) = match s {
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                span,
            } => {
                let value = lower_expr(value, scopes, sigs, ids)?;
                let binding = HirBinding {
                    id: ids.binding(),
                    name: name.clone(),
                    ty: ty.clone().unwrap_or_else(|| value.ty.clone()),
                    mutable: *mutable,
                    loan_id: matches!(value.kind, HirExprKind::Borrow { .. }).then(|| ids.loan()),
                    span: *span,
                };
                scopes
                    .last_mut()
                    .unwrap()
                    .insert(name.clone(), binding.clone());
                (*span, HirStmtKind::Let { binding, value })
            }
            Stmt::Assign { name, value, span } => {
                let target = lookup(scopes, name, *span)?;
                (
                    *span,
                    HirStmtKind::Assign {
                        target: target.id,
                        value: lower_expr(value, scopes, sigs, ids)?,
                    },
                )
            }
            Stmt::Return(e, sp) => (
                *sp,
                HirStmtKind::Return(
                    e.as_ref()
                        .map(|e| lower_expr(e, scopes, sigs, ids))
                        .transpose()?,
                ),
            ),
            Stmt::Print(e, sp) => (*sp, HirStmtKind::Print(lower_expr(e, scopes, sigs, ids)?)),
            Stmt::PrintErr(e, sp) => (
                *sp,
                HirStmtKind::PrintErr(lower_expr(e, scopes, sigs, ids)?),
            ),
            Stmt::If {
                cond,
                yes,
                no,
                span,
            } => (
                *span,
                HirStmtKind::If {
                    cond: lower_expr(cond, scopes, sigs, ids)?,
                    yes: lower_block(yes, scopes, sigs, ids, true)?,
                    no: lower_block(no, scopes, sigs, ids, true)?,
                },
            ),
            Stmt::While { cond, body, span } => (
                *span,
                HirStmtKind::Loop {
                    cond: lower_expr(cond, scopes, sigs, ids)?,
                    body: lower_block(body, scopes, sigs, ids, true)?,
                },
            ),
            Stmt::Break(sp) => (*sp, HirStmtKind::Break),
            Stmt::Continue(sp) => (*sp, HirStmtKind::Continue),
            Stmt::EndBorrow { name, span } => (
                *span,
                HirStmtKind::EndBorrow {
                    binding: lookup(scopes, name, *span)?.id,
                },
            ),
            Stmt::LibraryCall {
                module,
                operation,
                args,
                span,
            } => (
                *span,
                HirStmtKind::LibraryCall {
                    module: module.clone(),
                    operation: operation.clone(),
                    args: args
                        .iter()
                        .map(|e| lower_expr(e, scopes, sigs, ids))
                        .collect::<Result<_, _>>()?,
                },
            ),
            Stmt::Expr(e, sp) => (*sp, HirStmtKind::Expr(lower_expr(e, scopes, sigs, ids)?)),
        };
        statements.push(HirStmt {
            id: sid,
            span,
            kind,
        });
    }
    if nested {
        scopes.pop();
    }
    Ok(HirBlock { id, statements })
}
fn lower_expr(
    e: &Expr,
    scopes: &Scopes,
    sigs: &HashMap<String, Signature>,
    ids: &mut Ids,
) -> Result<HirExpr, Diagnostic> {
    let (span, ty, kind) = match e {
        Expr::Int(n, s) => (
            *s,
            if i32::try_from(*n).is_ok() {
                Type::I32
            } else {
                Type::I64
            },
            HirExprKind::Int(*n),
        ),
        Expr::Float(v, s) => (*s, Type::F64, HirExprKind::Float(*v)),
        Expr::Text(v, s) => (*s, Type::Text, HirExprKind::Text(v.clone())),
        Expr::Character(v, s) => (*s, Type::Char, HirExprKind::Character(*v)),
        Expr::Bool(v, s) => (*s, Type::Bool, HirExprKind::Bool(*v)),
        Expr::Name(n, s) => {
            let b = lookup(scopes, n, *s)?;
            (*s, b.ty, HirExprKind::Local(b.id))
        }
        Expr::Call(n, args, s) => {
            if n == "pastikan" {
                let args = args
                    .iter()
                    .map(|e| lower_expr(e, scopes, sigs, ids))
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    *s,
                    Type::Void,
                    HirExprKind::Call {
                        name: n.clone(),
                        args,
                    },
                )
            } else {
                let sig = sigs.get(n).ok_or_else(|| {
                    diag(
                        "VUE-HIR-002",
                        format!("signature fungsi '{n}' tidak ditemukan saat lowering HIR"),
                        *s,
                    )
                })?;
                (
                    *s,
                    sig.result.clone(),
                    HirExprKind::Call {
                        name: n.clone(),
                        args: args
                            .iter()
                            .map(|e| lower_expr(e, scopes, sigs, ids))
                            .collect::<Result<_, _>>()?,
                    },
                )
            }
        }
        Expr::Unary { op, value, span } => {
            let v = Box::new(lower_expr(value, scopes, sigs, ids)?);
            let ty = if *op == UnaryOp::Not {
                Type::Bool
            } else {
                v.ty.clone()
            };
            (*span, ty, HirExprKind::Unary { op: *op, value: v })
        }
        Expr::Move { value, span } => {
            let v = Box::new(lower_expr(value, scopes, sigs, ids)?);
            (*span, v.ty.clone(), HirExprKind::Move(v))
        }
        Expr::Borrow {
            mutable,
            value,
            span,
        } => {
            let v = Box::new(lower_expr(value, scopes, sigs, ids)?);
            (
                *span,
                v.ty.clone(),
                HirExprKind::Borrow {
                    mutable: *mutable,
                    value: v,
                },
            )
        }
        Expr::Binary {
            op,
            left,
            right,
            span,
        } => {
            let l = Box::new(lower_expr(left, scopes, sigs, ids)?);
            let r = Box::new(lower_expr(right, scopes, sigs, ids)?);
            let ty = if matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::And
                    | BinaryOp::Or
            ) {
                Type::Bool
            } else {
                l.ty.clone()
            };
            (
                *span,
                ty,
                HirExprKind::Binary {
                    op: *op,
                    left: l,
                    right: r,
                },
            )
        }
    };
    Ok(HirExpr {
        id: ids.node(),
        ty,
        span,
        kind,
    })
}

/// Verifikasi identitas node/binding, lingkup, tipe, signature, dan struktur alur.
pub fn verify(m: &HirModule) -> Result<(), Diagnostic> {
    let mut nodes = HashSet::new();
    let mut binds = HashSet::new();
    ins_node(m.id, Span::default(), &mut nodes)?;
    let sigs: HashMap<_, _> = m
        .functions
        .iter()
        .map(|f| {
            (
                f.name.clone(),
                Signature {
                    params: f.params.iter().map(|p| p.ty.clone()).collect(),
                    result: f.result.clone(),
                },
            )
        })
        .collect();
    if sigs.len() != m.functions.len() {
        return Err(diag(
            "VUE-HIR-003",
            "nama fungsi berulang dalam HIR",
            Span::default(),
        ));
    }
    for f in &m.functions {
        ins_node(f.id, f.span, &mut nodes)?;
        let mut scopes = vec![HashMap::new()];
        let mut names = HashSet::new();
        for p in &f.params {
            if !names.insert(&p.name) {
                return Err(diag(
                    "VUE-HIR-004",
                    "nama parameter berulang dalam HIR",
                    p.span,
                ));
            }
            ins_bind(p, &mut binds)?;
            scopes[0].insert(p.id, p.clone());
        }
        if f.result != Type::Void && !block_returns_hir(&f.body) {
            return Err(diag(
                "VUE-HIR-036",
                "tidak semua jalur fungsi HIR mengembalikan nilai",
                f.span,
            ));
        }
        verify_block(
            &f.body,
            &mut scopes,
            &mut nodes,
            &mut binds,
            &sigs,
            &f.result,
            0,
            false,
        )?;
        verify_loan_ids(f)?;
    }
    Ok(())
}
fn verify_loan_ids(function: &HirFunction) -> Result<(), Diagnostic> {
    fn block(
        body: &HirBlock,
        next: &mut HirLoanId,
        borrowers: &mut HashSet<BindingId>,
    ) -> Result<(), Diagnostic> {
        for stmt in &body.statements {
            match &stmt.kind {
                HirStmtKind::Let { binding, value } => {
                    let is_borrow = matches!(value.kind, HirExprKind::Borrow { .. });
                    match (is_borrow, binding.loan_id) {
                        (true, Some(id)) if id == *next => {
                            *next += 1;
                            borrowers.insert(binding.id);
                        }
                        (true, Some(_)) => {
                            return Err(diag(
                                "VUE-HIR-038",
                                "LoanId HIR tidak deterministik atau tidak berurutan",
                                stmt.span,
                            ));
                        }
                        (true, None) => {
                            return Err(diag(
                                "VUE-HIR-038",
                                "binding peminjam tidak memiliki LoanId",
                                stmt.span,
                            ));
                        }
                        (false, Some(_)) => {
                            return Err(diag(
                                "VUE-HIR-038",
                                "binding non-peminjam membawa LoanId",
                                stmt.span,
                            ));
                        }
                        (false, None) => {}
                    }
                }
                HirStmtKind::EndBorrow { binding } if !borrowers.contains(binding) => {
                    return Err(diag(
                        "VUE-HIR-039",
                        "vakh menunjuk binding yang bukan peminjam",
                        stmt.span,
                    ));
                }
                HirStmtKind::If { yes, no, .. } => {
                    block(yes, next, borrowers)?;
                    block(no, next, borrowers)?;
                }
                HirStmtKind::Loop { body, .. } => block(body, next, borrowers)?,
                _ => {}
            }
        }
        Ok(())
    }
    let mut next_loan = 0;
    block(&function.body, &mut next_loan, &mut HashSet::new())
}

fn block_returns_hir(block: &HirBlock) -> bool {
    match block.statements.last().map(|stmt| &stmt.kind) {
        Some(HirStmtKind::Return(_)) => true,
        Some(HirStmtKind::If { yes, no, .. }) => block_returns_hir(yes) && block_returns_hir(no),
        _ => false,
    }
}
fn ins_node(id: NodeId, sp: Span, set: &mut HashSet<NodeId>) -> Result<(), Diagnostic> {
    if set.insert(id) {
        Ok(())
    } else {
        Err(diag(
            "VUE-HIR-005",
            format!("identitas node HIR {id} digunakan berulang"),
            sp,
        ))
    }
}
fn ins_bind(b: &HirBinding, set: &mut HashSet<BindingId>) -> Result<(), Diagnostic> {
    if set.insert(b.id) {
        Ok(())
    } else {
        Err(diag(
            "VUE-HIR-006",
            format!("identitas binding HIR {} digunakan berulang", b.id),
            b.span,
        ))
    }
}
fn binding(
    scopes: &[HashMap<BindingId, HirBinding>],
    id: BindingId,
    sp: Span,
) -> Result<HirBinding, Diagnostic> {
    scopes
        .iter()
        .rev()
        .find_map(|s| s.get(&id))
        .cloned()
        .ok_or_else(|| {
            diag(
                "VUE-HIR-007",
                format!("binding HIR {id} tidak dikenal atau di luar lingkup"),
                sp,
            )
        })
}
fn compatible(e: &HirExpr, t: &Type) -> bool {
    e.ty == *t || (*t == Type::I64 && matches!(e.kind, HirExprKind::Int(_)))
}
#[allow(clippy::too_many_arguments)]
fn verify_block(
    b: &HirBlock,
    scopes: &mut Vec<HashMap<BindingId, HirBinding>>,
    nodes: &mut HashSet<NodeId>,
    binds: &mut HashSet<BindingId>,
    sigs: &HashMap<String, Signature>,
    ret: &Type,
    loops: usize,
    nested: bool,
) -> Result<(), Diagnostic> {
    ins_node(b.id, Span::default(), nodes)?;
    if nested {
        scopes.push(HashMap::new());
    }
    for s in &b.statements {
        ins_node(s.id, s.span, nodes)?;
        match &s.kind {
            HirStmtKind::Let { binding: b, value } => {
                verify_expr(value, scopes, nodes, sigs)?;
                if !compatible(value, &b.ty) {
                    return Err(diag(
                        "VUE-HIR-008",
                        "tipe nilai deklarasi tidak sesuai tipe binding HIR",
                        s.span,
                    ));
                }
                if scopes
                    .last()
                    .unwrap()
                    .values()
                    .any(|prior| prior.name == b.name)
                {
                    return Err(diag(
                        "VUE-HIR-035",
                        format!("nama '{}' berulang dalam lingkup HIR", b.name),
                        b.span,
                    ));
                }
                ins_bind(b, binds)?;
                scopes.last_mut().unwrap().insert(b.id, b.clone());
            }
            HirStmtKind::Assign { target, value } => {
                verify_expr(value, scopes, nodes, sigs)?;
                let b = binding(scopes, *target, s.span)?;
                if !b.mutable {
                    return Err(diag(
                        "VUE-HIR-009",
                        format!("binding '{}' tidak dapat diubah", b.name),
                        s.span,
                    ));
                }
                if !compatible(value, &b.ty) {
                    return Err(diag(
                        "VUE-HIR-010",
                        "tipe assignment HIR tidak sesuai binding",
                        s.span,
                    ));
                }
            }
            HirStmtKind::Return(e) => match e {
                Some(e) => {
                    verify_expr(e, scopes, nodes, sigs)?;
                    if !compatible(e, ret) {
                        return Err(diag(
                            "VUE-HIR-011",
                            "tipe return tidak sesuai signature HIR",
                            s.span,
                        ));
                    }
                }
                None if *ret != Type::Void => {
                    return Err(diag(
                        "VUE-HIR-012",
                        "return tanpa nilai pada fungsi non-void HIR",
                        s.span,
                    ));
                }
                _ => {}
            },
            HirStmtKind::Print(e) | HirStmtKind::PrintErr(e) => {
                verify_expr(e, scopes, nodes, sigs)?;
                if !matches!(
                    e.ty,
                    Type::I32 | Type::I64 | Type::F64 | Type::Bool | Type::Text | Type::Char
                ) {
                    return Err(diag(
                        "VUE-HIR-033",
                        "nilai tidak dapat dicetak menurut tipe HIR",
                        e.span,
                    ));
                }
            }
            HirStmtKind::Expr(e) => verify_expr(e, scopes, nodes, sigs)?,
            HirStmtKind::If { cond, yes, no } => {
                verify_expr(cond, scopes, nodes, sigs)?;
                if cond.ty != Type::Bool {
                    return Err(diag("VUE-HIR-013", "kondisi if HIR harus bool", cond.span));
                }
                verify_block(yes, scopes, nodes, binds, sigs, ret, loops, true)?;
                verify_block(no, scopes, nodes, binds, sigs, ret, loops, true)?
            }
            HirStmtKind::Loop { cond, body } => {
                verify_expr(cond, scopes, nodes, sigs)?;
                if cond.ty != Type::Bool {
                    return Err(diag(
                        "VUE-HIR-014",
                        "kondisi loop HIR harus bool",
                        cond.span,
                    ));
                }
                verify_block(body, scopes, nodes, binds, sigs, ret, loops + 1, true)?
            }
            HirStmtKind::Break | HirStmtKind::Continue if loops == 0 => {
                return Err(diag(
                    "VUE-HIR-015",
                    "break/continue HIR berada di luar loop",
                    s.span,
                ));
            }
            HirStmtKind::Break | HirStmtKind::Continue => {}
            HirStmtKind::EndBorrow { binding: id } => {
                binding(scopes, *id, s.span)?;
            }
            HirStmtKind::LibraryCall {
                module,
                operation,
                args,
            } => {
                let intrinsic = vie_stdlib::cari(module, operation).ok_or_else(|| {
                    diag(
                        "VUE-HIR-030",
                        format!("intrinsik {module}.{operation} tidak terdaftar pada HIR"),
                        s.span,
                    )
                })?;
                if args.len() != intrinsic.signature().parameter.len() {
                    return Err(diag(
                        "VUE-HIR-031",
                        "jumlah argumen intrinsik HIR tidak sesuai signature",
                        s.span,
                    ));
                }
                for e in args {
                    verify_expr(e, scopes, nodes, sigs)?;
                    if e.ty != Type::I32 {
                        return Err(diag(
                            "VUE-HIR-032",
                            "argumen intrinsik HIR harus bertipe i32",
                            e.span,
                        ));
                    }
                }
            }
        }
    }
    if nested {
        scopes.pop();
    }
    Ok(())
}
fn verify_expr(
    e: &HirExpr,
    scopes: &[HashMap<BindingId, HirBinding>],
    nodes: &mut HashSet<NodeId>,
    sigs: &HashMap<String, Signature>,
) -> Result<(), Diagnostic> {
    ins_node(e.id, e.span, nodes)?;
    match &e.kind {
        HirExprKind::Int(n) => {
            let valid = match e.ty {
                Type::I32 => i32::try_from(*n).is_ok(),
                Type::I64 => true,
                _ => false,
            };
            if !valid {
                return Err(diag(
                    "VUE-HIR-016",
                    "tipe literal integer HIR tidak konsisten",
                    e.span,
                ));
            }
        }
        HirExprKind::Float(value) if e.ty != Type::F64 || !value.is_finite() => {
            return Err(diag(
                "VUE-HIR-035",
                "literal f64 HIR harus finite dan bertipe f64",
                e.span,
            ));
        }
        HirExprKind::Character(_) if e.ty != Type::Char => {
            return Err(diag(
                "VUE-HIR-037",
                "tipe literal karakter HIR tidak konsisten",
                e.span,
            ));
        }
        HirExprKind::Text(_) if e.ty != Type::Text => {
            return Err(diag(
                "VUE-HIR-017",
                "tipe literal teks HIR tidak konsisten",
                e.span,
            ));
        }
        HirExprKind::Bool(_) if e.ty != Type::Bool => {
            return Err(diag(
                "VUE-HIR-018",
                "tipe literal bool HIR tidak konsisten",
                e.span,
            ));
        }
        HirExprKind::Local(id) => {
            if binding(scopes, *id, e.span)?.ty != e.ty {
                return Err(diag(
                    "VUE-HIR-019",
                    "tipe referensi binding HIR tidak konsisten",
                    e.span,
                ));
            }
        }
        HirExprKind::Call { name, args } => {
            if name == "pastikan" {
                if args.len() != 1 || e.ty != Type::Void {
                    return Err(diag(
                        "VUE-HIR-038",
                        "assertion HIR harus menerima satu argumen dan menghasilkan void",
                        e.span,
                    ));
                }
                verify_expr(&args[0], scopes, nodes, sigs)?;
                if args[0].ty != Type::Bool {
                    return Err(diag(
                        "VUE-HIR-039",
                        "kondisi assertion HIR harus bool",
                        args[0].span,
                    ));
                }
            } else {
                let sig = sigs.get(name).ok_or_else(|| {
                    diag(
                        "VUE-HIR-020",
                        format!("fungsi '{name}' tidak ada dalam signature HIR"),
                        e.span,
                    )
                })?;
                if args.len() != sig.params.len() {
                    return Err(diag(
                        "VUE-HIR-021",
                        format!("jumlah argumen '{name}' tidak sesuai signature HIR"),
                        e.span,
                    ));
                }
                for (a, t) in args.iter().zip(&sig.params) {
                    verify_expr(a, scopes, nodes, sigs)?;
                    if !compatible(a, t) {
                        return Err(diag(
                            "VUE-HIR-022",
                            "tipe argumen tidak sesuai signature HIR",
                            a.span,
                        ));
                    }
                }
                if e.ty != sig.result {
                    return Err(diag(
                        "VUE-HIR-023",
                        "tipe hasil panggilan tidak sesuai signature HIR",
                        e.span,
                    ));
                }
            }
        }
        HirExprKind::Unary { op, value } => {
            verify_expr(value, scopes, nodes, sigs)?;
            let t = match op {
                UnaryOp::Neg if matches!(value.ty, Type::I32 | Type::I64 | Type::F64) => {
                    value.ty.clone()
                }
                UnaryOp::Not if value.ty == Type::Bool => Type::Bool,
                _ => {
                    return Err(diag(
                        "VUE-HIR-024",
                        "operator unary tidak sesuai tipe operand HIR",
                        e.span,
                    ));
                }
            };
            if e.ty != t {
                return Err(diag(
                    "VUE-HIR-025",
                    "tipe hasil unary HIR tidak konsisten",
                    e.span,
                ));
            }
        }
        HirExprKind::Move(v) | HirExprKind::Borrow { value: v, .. } => {
            verify_expr(v, scopes, nodes, sigs)?;
            if e.ty != v.ty {
                return Err(diag(
                    "VUE-HIR-026",
                    "tipe move/borrow berbeda dari nilai asal",
                    e.span,
                ));
            }
        }
        HirExprKind::Binary { op, left, right } => {
            verify_expr(left, scopes, nodes, sigs)?;
            verify_expr(right, scopes, nodes, sigs)?;
            if left.ty != right.ty {
                return Err(diag(
                    "VUE-HIR-027",
                    "tipe operand binary HIR berbeda",
                    e.span,
                ));
            }
            let t = match op {
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod
                    if matches!(left.ty, Type::I32 | Type::I64 | Type::F64) =>
                {
                    left.ty.clone()
                }
                BinaryOp::Eq | BinaryOp::Ne if left.ty != Type::Void => Type::Bool,
                BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                    if matches!(left.ty, Type::I32 | Type::I64 | Type::F64) =>
                {
                    Type::Bool
                }
                BinaryOp::And | BinaryOp::Or if left.ty == Type::Bool => Type::Bool,
                _ => {
                    return Err(diag(
                        "VUE-HIR-028",
                        "operator binary tidak sesuai tipe operand HIR",
                        e.span,
                    ));
                }
            };
            if e.ty != t {
                return Err(diag(
                    "VUE-HIR-029",
                    "tipe hasil binary HIR tidak konsisten",
                    e.span,
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

/// Adapter sementara menuju AST yang masih digunakan generator LLVM.
pub fn to_ast(m: &HirModule) -> Result<Program, Diagnostic> {
    let mut functions = Vec::with_capacity(m.functions.len());
    for f in &m.functions {
        let mut names = HashMap::new();
        for p in &f.params {
            names.insert(p.id, p.name.clone());
        }
        functions.push(Function {
            name: f.name.clone(),
            params: f
                .params
                .iter()
                .map(|p| Param {
                    name: p.name.clone(),
                    ty: p.ty.clone(),
                    span: p.span,
                })
                .collect(),
            result: f.result.clone(),
            body: block_ast(&f.body, &mut names)?,
            span: f.span,
        });
    }
    Ok(Program {
        modul: m.modul.clone(),
        imports: m.imports.clone(),
        functions,
    })
}
fn block_ast(
    b: &HirBlock,
    names: &mut HashMap<BindingId, String>,
) -> Result<Vec<Stmt>, Diagnostic> {
    let mut out = Vec::with_capacity(b.statements.len());
    for s in &b.statements {
        let kind = match &s.kind {
            HirStmtKind::Let { binding, value } => {
                names.insert(binding.id, binding.name.clone());
                Stmt::Let {
                    name: binding.name.clone(),
                    mutable: binding.mutable,
                    ty: Some(binding.ty.clone()),
                    value: expr_ast(value, names)?,
                    span: s.span,
                }
            }
            HirStmtKind::Assign { target, value } => Stmt::Assign {
                name: lookup_id(names, *target, s.span)?,
                value: expr_ast(value, names)?,
                span: s.span,
            },
            HirStmtKind::Return(e) => {
                Stmt::Return(e.as_ref().map(|e| expr_ast(e, names)).transpose()?, s.span)
            }
            HirStmtKind::Print(e) => Stmt::Print(expr_ast(e, names)?, s.span),
            HirStmtKind::PrintErr(e) => Stmt::PrintErr(expr_ast(e, names)?, s.span),
            HirStmtKind::If { cond, yes, no } => {
                let mut yes_names = names.clone();
                let mut no_names = names.clone();
                Stmt::If {
                    cond: expr_ast(cond, names)?,
                    yes: block_ast(yes, &mut yes_names)?,
                    no: block_ast(no, &mut no_names)?,
                    span: s.span,
                }
            }
            HirStmtKind::Loop { cond, body } => {
                let mut body_names = names.clone();
                Stmt::While {
                    cond: expr_ast(cond, names)?,
                    body: block_ast(body, &mut body_names)?,
                    span: s.span,
                }
            }
            HirStmtKind::Break => Stmt::Break(s.span),
            HirStmtKind::Continue => Stmt::Continue(s.span),
            HirStmtKind::EndBorrow { binding } => Stmt::EndBorrow {
                name: lookup_id(names, *binding, s.span)?,
                span: s.span,
            },
            HirStmtKind::LibraryCall {
                module,
                operation,
                args,
            } => Stmt::LibraryCall {
                module: module.clone(),
                operation: operation.clone(),
                args: args
                    .iter()
                    .map(|e| expr_ast(e, names))
                    .collect::<Result<_, _>>()?,
                span: s.span,
            },
            HirStmtKind::Expr(e) => Stmt::Expr(expr_ast(e, names)?, s.span),
        };
        out.push(kind);
    }
    Ok(out)
}
fn lookup_id(
    names: &HashMap<BindingId, String>,
    id: BindingId,
    span: Span,
) -> Result<String, Diagnostic> {
    names.get(&id).cloned().ok_or_else(|| {
        diag(
            "VUE-HIR-034",
            format!("binding HIR {id} tidak dapat dipulihkan untuk adapter AST"),
            span,
        )
    })
}
fn expr_ast(e: &HirExpr, names: &HashMap<BindingId, String>) -> Result<Expr, Diagnostic> {
    Ok(match &e.kind {
        HirExprKind::Int(n) => Expr::Int(*n, e.span),
        HirExprKind::Float(n) => Expr::Float(*n, e.span),
        HirExprKind::Text(s) => Expr::Text(s.clone(), e.span),
        HirExprKind::Character(c) => Expr::Character(*c, e.span),
        HirExprKind::Bool(b) => Expr::Bool(*b, e.span),
        HirExprKind::Local(id) => Expr::Name(lookup_id(names, *id, e.span)?, e.span),
        HirExprKind::Call { name, args } => Expr::Call(
            name.clone(),
            args.iter()
                .map(|e| expr_ast(e, names))
                .collect::<Result<_, _>>()?,
            e.span,
        ),
        HirExprKind::Unary { op, value } => Expr::Unary {
            op: *op,
            value: Box::new(expr_ast(value, names)?),
            span: e.span,
        },
        HirExprKind::Move(v) => Expr::Move {
            value: Box::new(expr_ast(v, names)?),
            span: e.span,
        },
        HirExprKind::Borrow { mutable, value } => Expr::Borrow {
            mutable: *mutable,
            value: Box::new(expr_ast(value, names)?),
            span: e.span,
        },
        HirExprKind::Binary { op, left, right } => Expr::Binary {
            op: *op,
            left: Box::new(expr_ast(left, names)?),
            right: Box::new(expr_ast(right, names)?),
            span: e.span,
        },
    })
}
