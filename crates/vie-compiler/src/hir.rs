//! HIR bertipe yang terpisah dari AST parser.
use crate::{Diagnostic, Signature, diag};
use std::collections::{HashMap, HashSet};
use vie_syntax::{BinaryOp, Expr, Function, Param, Program, Span, Stmt, StructDecl, Type, UnaryOp};

pub type NodeId = u32;
pub type BindingId = u32;
pub type HirLoanId = u32;
#[derive(Clone, Debug, PartialEq)]
pub struct HirModule {
    pub id: NodeId,
    pub modul: Option<String>,
    pub imports: Vec<String>,
    pub structs: Vec<StructDecl>,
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
    AssignField {
        target: BindingId,
        fields: Vec<u32>,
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
    Construct {
        name: String,
        /// (indeks field sesuai deklarasi Struct, ekspresi dalam urutan source)
        fields: Vec<(u32, HirExpr)>,
    },
    Field {
        value: Box<HirExpr>,
        index: u32,
    },
    /// Dereference internal HIR operation. Parser belum menyediakan sintaksnya.
    Deref(Box<HirExpr>),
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
        let body = lower_block(&f.body, &mut scopes, sigs, &p.structs, &mut ids, false)?;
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
        structs: p.structs.clone(),
        functions,
    })
}
fn lower_block(
    body: &[Stmt],
    scopes: &mut Scopes,
    sigs: &HashMap<String, Signature>,
    structs: &[StructDecl],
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
                let mut value = lower_expr(value, scopes, sigs, structs, ids)?;
                let loan_id = matches!(value.kind, HirExprKind::Borrow { .. }).then(|| ids.loan());
                let mut binding_ty = ty.clone().unwrap_or_else(|| value.ty.clone());
                if let Type::Reference { kind, referent, .. } = &binding_ty {
                    if let Some(loan_id) = loan_id {
                        crate::reference::ReferenceType::new(
                            *kind,
                            (**referent).clone(),
                            vie_syntax::RegionId(loan_id),
                        )
                        .map_err(|message| diag("VUE-REF-014", message, *span))?;
                        let HirExprKind::Borrow {
                            mutable,
                            value: origin,
                        } = &value.kind
                        else {
                            unreachable!()
                        };
                        if **referent != origin.ty
                            || (*kind == vie_syntax::ReferenceKind::Exclusive) != *mutable
                        {
                            return Err(diag(
                                "VUE-REF-007",
                                "kind atau referent reference tidak sesuai borrow origin",
                                *span,
                            ));
                        }
                        let reference = Type::Reference {
                            kind: *kind,
                            referent: referent.clone(),
                            region: vie_syntax::RegionId(loan_id),
                        };
                        value.ty = reference.clone();
                        binding_ty = reference;
                    } else if !matches!(value.kind, HirExprKind::Call { .. })
                        || !crate::reference::parameter_compatible(&value.ty, &binding_ty)
                    {
                        return Err(diag(
                            "VUE-REF-006",
                            "reference local hanya boleh berasal dari borrow atau return reference tervalidasi",
                            *span,
                        ));
                    } else {
                        binding_ty = value.ty.clone();
                    }
                }
                let binding = HirBinding {
                    id: ids.binding(),
                    name: name.clone(),
                    ty: binding_ty,
                    mutable: *mutable,
                    loan_id,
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
                        value: lower_expr(value, scopes, sigs, structs, ids)?,
                    },
                )
            }
            Stmt::AssignField {
                root,
                fields,
                value,
                span,
            } => {
                let target = lookup(scopes, root, *span)?;
                let mut ty = target.ty.clone();
                let mut indexes = Vec::new();
                for field in fields {
                    let Type::Struct(ref name) = ty else {
                        return Err(diag(
                            "VUE-HIR-042",
                            format!("field diakses pada tipe non-struktur {ty:?}"),
                            *span,
                        ));
                    };
                    let decl = structs.iter().find(|d| d.name == *name).ok_or_else(|| {
                        diag(
                            "VUE-HIR-043",
                            format!("struktur '{name}' tidak dikenal"),
                            *span,
                        )
                    })?;
                    let (index, item) = decl
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| f.name == *field)
                        .ok_or_else(|| {
                            diag(
                                "VUE-HIR-044",
                                format!("field '{field}' tidak ada pada struktur '{name}'"),
                                *span,
                            )
                        })?;
                    indexes.push(index as u32);
                    ty = item.ty.clone();
                }
                let mut value = lower_expr(value, scopes, sigs, structs, ids)?;
                let borrowed_reference = match (&ty, &value.kind) {
                    (
                        Type::Reference { kind, referent, .. },
                        HirExprKind::Borrow { mutable, .. },
                    ) => Some((*kind, referent.clone(), *mutable)),
                    _ => None,
                };
                if let Some((kind, referent, mutable)) = borrowed_reference {
                    if *referent != value.ty
                        || (kind == vie_syntax::ReferenceKind::Exclusive) != mutable
                    {
                        return Err(diag(
                            "VUE-REF-007",
                            "kind atau referent reference field tidak sesuai borrow origin",
                            value.span,
                        ));
                    }
                    value.ty = Type::Reference {
                        kind,
                        referent,
                        region: vie_syntax::RegionId(ids.loan()),
                    };
                }
                let replaces_reference = match (&ty, &value.ty) {
                    (
                        Type::Reference {
                            kind: target_kind,
                            referent: target_type,
                            ..
                        },
                        Type::Reference {
                            kind: value_kind,
                            referent: value_type,
                            ..
                        },
                    ) => target_kind == value_kind && target_type == value_type,
                    _ => false,
                };
                let expected = match ty {
                    Type::Reference { .. } if replaces_reference => ty.clone(),
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    } => {
                        return Err(diag(
                            "VUE-REF-011",
                            "write melalui shared reference field tidak diizinkan",
                            *span,
                        ));
                    }
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        referent,
                        ..
                    } => *referent,
                    other => other,
                };
                if value.ty != expected
                    && !crate::reference::parameter_compatible(&value.ty, &expected)
                    && !(expected == Type::I64 && matches!(value.kind, HirExprKind::Int(_)))
                {
                    return Err(diag(
                        "VUE-HIR-045",
                        format!(
                            "nilai field bertipe {:?}, field meminta {expected:?}",
                            value.ty
                        ),
                        *span,
                    ));
                }
                (
                    *span,
                    HirStmtKind::AssignField {
                        target: target.id,
                        fields: indexes,
                        value,
                    },
                )
            }
            Stmt::Return(e, sp) => (
                *sp,
                HirStmtKind::Return(
                    e.as_ref()
                        .map(|e| lower_expr(e, scopes, sigs, structs, ids))
                        .transpose()?,
                ),
            ),
            Stmt::Print(e, sp) => (
                *sp,
                HirStmtKind::Print(lower_expr(e, scopes, sigs, structs, ids)?),
            ),
            Stmt::PrintErr(e, sp) => (
                *sp,
                HirStmtKind::PrintErr(lower_expr(e, scopes, sigs, structs, ids)?),
            ),
            Stmt::If {
                cond,
                yes,
                no,
                span,
            } => (
                *span,
                HirStmtKind::If {
                    cond: lower_expr(cond, scopes, sigs, structs, ids)?,
                    yes: lower_block(yes, scopes, sigs, structs, ids, true)?,
                    no: lower_block(no, scopes, sigs, structs, ids, true)?,
                },
            ),
            Stmt::While { cond, body, span } => (
                *span,
                HirStmtKind::Loop {
                    cond: lower_expr(cond, scopes, sigs, structs, ids)?,
                    body: lower_block(body, scopes, sigs, structs, ids, true)?,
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
                        .map(|e| lower_expr(e, scopes, sigs, structs, ids))
                        .collect::<Result<_, _>>()?,
                },
            ),
            Stmt::Expr(e, sp) => (
                *sp,
                HirStmtKind::Expr(lower_expr(e, scopes, sigs, structs, ids)?),
            ),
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
    structs: &[StructDecl],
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
                    .map(|e| lower_expr(e, scopes, sigs, structs, ids))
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
                let sig = sigs
                    .get(n)
                    .cloned()
                    .or_else(|| crate::builtin_signature(n))
                    .ok_or_else(|| {
                        diag(
                            "VUE-HIR-002",
                            format!("signature fungsi '{n}' tidak ditemukan saat lowering HIR"),
                            *s,
                        )
                    })?;
                let lowered_args = args
                    .iter()
                    .map(|e| lower_expr(e, scopes, sigs, structs, ids))
                    .collect::<Result<Vec<_>, _>>()?;
                let mut result = sig.result.clone();
                if let Some(origin) =
                    crate::reference::resolve_return_origin(&sig.result, &sig.params)
                    && let Type::Reference { region, .. } = &mut result
                    && let Type::Reference { .. } = lowered_args[origin.parameter_index].ty
                {
                    *region = vie_syntax::RegionId(ids.loan());
                }
                (
                    *s,
                    result,
                    HirExprKind::Call {
                        name: n.clone(),
                        args: lowered_args,
                    },
                )
            }
        }
        Expr::Struct { name, fields, span } => {
            let decl = structs.iter().find(|d| d.name == *name).ok_or_else(|| {
                diag(
                    "VUE-HIR-043",
                    format!("struktur '{name}' tidak dikenal"),
                    *span,
                )
            })?;
            // Evaluasi initializer mengikuti urutan penulisan source. Indeks field
            // tetap disimpan agar layout LLVM mengikuti urutan deklarasi struktur.
            let mut lowered = Vec::with_capacity(fields.len());
            let mut seen = HashSet::new();
            for (field_name, value) in fields {
                if !seen.insert(field_name.as_str()) {
                    return Err(diag(
                        "VUE-HIR-047",
                        format!("initializer field '{field_name}' berulang"),
                        *span,
                    ));
                }
                let (index, _) = decl
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, field)| field.name == *field_name)
                    .ok_or_else(|| {
                        diag(
                            "VUE-HIR-047",
                            format!("field initializer '{field_name}' tidak dikenal"),
                            *span,
                        )
                    })?;
                let (_, field) = decl
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, field)| field.name == *field_name)
                    .unwrap();
                let mut expression = lower_expr(value, scopes, sigs, structs, ids)?;
                if let (Type::Reference { kind, referent, .. }, Expr::Borrow { mutable, .. }) =
                    (&field.ty, value)
                {
                    if **referent != expression.ty
                        || (*kind == vie_syntax::ReferenceKind::Exclusive) != *mutable
                    {
                        return Err(diag(
                            "VUE-REF-007",
                            "kind atau referent reference field tidak sesuai borrow origin",
                            expression.span,
                        ));
                    }
                    let loan_id = ids.loan();
                    expression.ty = Type::Reference {
                        kind: *kind,
                        referent: referent.clone(),
                        region: vie_syntax::RegionId(loan_id),
                    };
                } else if let Type::Reference { kind, referent, .. } = &field.ty {
                    if !matches!(
                        expression.ty,
                        Type::Reference {
                            kind: got_kind,
                            referent: ref got_referent,
                            ..
                        } if got_kind == *kind && **got_referent == **referent
                    ) {
                        return Err(diag(
                            "VUE-REF-007",
                            "kind atau referent reference field tidak sesuai initializer",
                            expression.span,
                        ));
                    }
                    if *kind == vie_syntax::ReferenceKind::Exclusive
                        && !matches!(
                            expression.kind,
                            HirExprKind::Move(_) | HirExprKind::Call { .. }
                        )
                    {
                        return Err(diag(
                            "VUE-REF-022",
                            "exclusive reference field harus diinisialisasi dari vpinm, vlih, atau hasil call",
                            expression.span,
                        ));
                    }
                }
                lowered.push((index as u32, expression));
            }
            if seen.len() != decl.fields.len() {
                let missing = decl
                    .fields
                    .iter()
                    .find(|field| !seen.contains(field.name.as_str()))
                    .map(|field| field.name.as_str())
                    .unwrap_or("?");
                return Err(diag(
                    "VUE-HIR-046",
                    format!("initializer field '{missing}' tidak ada"),
                    *span,
                ));
            }
            (
                *span,
                Type::Struct(name.clone()),
                HirExprKind::Construct {
                    name: name.clone(),
                    fields: lowered,
                },
            )
        }
        Expr::Field { value, name, span } => {
            let base = Box::new(lower_expr(value, scopes, sigs, structs, ids)?);
            let Type::Struct(ref struct_name) = base.ty else {
                return Err(diag(
                    "VUE-HIR-042",
                    format!("field diakses pada tipe non-struktur {:?}", base.ty),
                    *span,
                ));
            };
            let decl = structs
                .iter()
                .find(|d| d.name == *struct_name)
                .ok_or_else(|| {
                    diag(
                        "VUE-HIR-043",
                        format!("struktur '{struct_name}' tidak dikenal"),
                        *span,
                    )
                })?;
            let (index, field) = decl
                .fields
                .iter()
                .enumerate()
                .find(|(_, f)| f.name == *name)
                .ok_or_else(|| {
                    diag(
                        "VUE-HIR-044",
                        format!("field '{name}' tidak ada pada struktur '{struct_name}'"),
                        *span,
                    )
                })?;
            (
                *span,
                field.ty.clone(),
                HirExprKind::Field {
                    value: base,
                    index: index as u32,
                },
            )
        }
        Expr::Unary {
            op: UnaryOp::Deref,
            value,
            span,
        } => {
            let v = Box::new(lower_expr(value, scopes, sigs, structs, ids)?);
            let Type::Reference { referent, .. } = &v.ty else {
                return Err(diag(
                    "VUE-REF-009",
                    "dereference memerlukan reference type",
                    *span,
                ));
            };
            (*span, (**referent).clone(), HirExprKind::Deref(v))
        }
        Expr::Unary { op, value, span } => {
            let v = Box::new(lower_expr(value, scopes, sigs, structs, ids)?);
            let ty = if *op == UnaryOp::Not {
                Type::Bool
            } else {
                v.ty.clone()
            };
            (*span, ty, HirExprKind::Unary { op: *op, value: v })
        }
        Expr::Move { value, span } => {
            let v = Box::new(lower_expr(value, scopes, sigs, structs, ids)?);
            (*span, v.ty.clone(), HirExprKind::Move(v))
        }
        Expr::Borrow {
            mutable,
            value,
            span,
        } => {
            let v = Box::new(lower_expr(value, scopes, sigs, structs, ids)?);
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
            let l = Box::new(lower_expr(left, scopes, sigs, structs, ids)?);
            let r = Box::new(lower_expr(right, scopes, sigs, structs, ids)?);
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

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct HirParamOrigin {
    parameter: usize,
    path: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum HirProv {
    /// No provenance has reached this path yet. Used as the bottom element while
    /// solving recursive summaries.
    NonRef,
    ParamRefs(std::collections::BTreeSet<HirParamOrigin>),
    LocalRef,
}

type HirProvTree = HashMap<Vec<u32>, HirProv>;
type HirFunctionSummaries = HashMap<String, HirProvTree>;
pub(crate) type HirCallReferenceOrigins =
    HashMap<String, HashMap<Vec<u32>, Vec<(usize, Vec<u32>)>>>;

fn join_hir_provenance(left: Option<&HirProv>, right: Option<&HirProv>) -> Option<HirProv> {
    match (left, right) {
        (None, None) => None,
        (Some(HirProv::ParamRefs(a)), Some(HirProv::ParamRefs(b))) => {
            let mut origins = a.clone();
            origins.extend(b.iter().cloned());
            Some(HirProv::ParamRefs(origins))
        }
        (Some(HirProv::LocalRef), _) | (_, Some(HirProv::LocalRef)) => Some(HirProv::LocalRef),
        (Some(HirProv::NonRef), Some(HirProv::NonRef)) => Some(HirProv::NonRef),
        (Some(_), None) | (None, Some(_)) => Some(HirProv::LocalRef),
        (Some(HirProv::NonRef), Some(HirProv::ParamRefs(_)))
        | (Some(HirProv::ParamRefs(_)), Some(HirProv::NonRef)) => Some(HirProv::LocalRef),
    }
}

fn hir_result_carries_reference(ty: &Type, structs: &[StructDecl]) -> bool {
    matches!(ty, Type::Reference { .. }) || crate::contains_stored_reference(ty, structs)
}

fn hir_expr_provenance(
    expr: &HirExpr,
    structs: &[StructDecl],
    scopes: &[HashMap<BindingId, HirProvTree>],
    summaries: &HirFunctionSummaries,
) -> HirProvTree {
    fn lookup(scopes: &[HashMap<BindingId, HirProvTree>], id: BindingId) -> HirProvTree {
        scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(&id).cloned())
            .unwrap_or_default()
    }
    fn prefix(tree: HirProvTree, index: u32) -> HirProvTree {
        tree.into_iter()
            .map(|(path, prov)| {
                let mut full = Vec::with_capacity(path.len() + 1);
                full.push(index);
                full.extend(path);
                (full, prov)
            })
            .collect()
    }
    fn select(tree: HirProvTree, index: u32) -> HirProvTree {
        tree.into_iter()
            .filter_map(|(path, prov)| {
                (path.first() == Some(&index)).then(|| (path[1..].to_vec(), prov))
            })
            .collect()
    }
    fn merge_prov(left: HirProv, right: HirProv) -> HirProv {
        match (left, right) {
            (HirProv::ParamRefs(mut left), HirProv::ParamRefs(right)) => {
                left.extend(right);
                HirProv::ParamRefs(left)
            }
            (HirProv::LocalRef, _) | (_, HirProv::LocalRef) => HirProv::LocalRef,
            (HirProv::NonRef, other) | (other, HirProv::NonRef) => other,
        }
    }
    match &expr.kind {
        HirExprKind::Local(id) => lookup(scopes, *id),
        HirExprKind::Move(value) => hir_expr_provenance(value, structs, scopes, summaries),
        HirExprKind::Field { value, index } => select(
            hir_expr_provenance(value, structs, scopes, summaries),
            *index,
        ),
        HirExprKind::Borrow { value, .. } => {
            fn owner_origins(
                expr: &HirExpr,
                structs: &[StructDecl],
                scopes: &[HashMap<BindingId, HirProvTree>],
                summaries: &HirFunctionSummaries,
            ) -> Option<std::collections::BTreeSet<HirParamOrigin>> {
                match &expr.kind {
                    HirExprKind::Deref(inner) => {
                        hir_expr_provenance(inner, structs, scopes, summaries)
                            .get(&Vec::new())
                            .and_then(|p| match p {
                                HirProv::ParamRefs(origins) => Some(origins.clone()),
                                _ => None,
                            })
                    }
                    HirExprKind::Field { value, .. } => {
                        owner_origins(value, structs, scopes, summaries)
                    }
                    _ => None,
                }
            }
            HashMap::from([(
                Vec::new(),
                owner_origins(value, structs, scopes, summaries)
                    .map(HirProv::ParamRefs)
                    .unwrap_or(HirProv::LocalRef),
            )])
        }
        HirExprKind::Construct { name, fields } => {
            let Some(decl) = structs.iter().find(|decl| decl.name == *name) else {
                return HashMap::new();
            };
            let mut result = HirProvTree::new();
            for (index, field) in fields {
                if decl.fields.get(*index as usize).is_some() {
                    result.extend(prefix(
                        hir_expr_provenance(field, structs, scopes, summaries),
                        *index,
                    ));
                }
            }
            result
        }
        HirExprKind::Call { name, args } => {
            let Some(summary) = summaries.get(name) else {
                return HashMap::new();
            };
            let actuals: Vec<_> = args
                .iter()
                .map(|arg| hir_expr_provenance(arg, structs, scopes, summaries))
                .collect();
            let mut result = HirProvTree::new();
            for (result_path, callee_origin) in summary {
                let resolved = match callee_origin {
                    HirProv::LocalRef => HirProv::LocalRef,
                    HirProv::NonRef => HirProv::NonRef,
                    HirProv::ParamRefs(origins) => {
                        let mut provenance = HirProv::NonRef;
                        for origin in origins {
                            let Some(actual) = actuals.get(origin.parameter) else {
                                provenance = HirProv::LocalRef;
                                break;
                            };
                            let actual_prov = actual
                                .get(&origin.path)
                                .cloned()
                                .unwrap_or(HirProv::LocalRef);
                            provenance = merge_prov(provenance, actual_prov);
                        }
                        provenance
                    }
                };
                result.insert(result_path.clone(), resolved);
            }
            // Missing paths remain absent (the least fixed-point element). Return validation
            // rejects any declared reference path that is still absent after convergence.
            result
        }
        _ => HashMap::new(),
    }
}

fn hir_function_summary(
    f: &HirFunction,
    structs: &[StructDecl],
    summaries: &HirFunctionSummaries,
) -> HirProvTree {
    let mut scopes: Vec<HashMap<BindingId, HirProvTree>> = vec![HashMap::new()];
    fn collect_types(block: &HirBlock, types: &mut HashMap<BindingId, Type>) {
        for stmt in &block.statements {
            match &stmt.kind {
                HirStmtKind::Let { binding, .. } => {
                    types.insert(binding.id, binding.ty.clone());
                }
                HirStmtKind::If { yes, no, .. } => {
                    collect_types(yes, types);
                    collect_types(no, types);
                }
                HirStmtKind::Loop { body, .. } => collect_types(body, types),
                _ => {}
            }
        }
    }
    let mut binding_types: HashMap<_, _> = f.params.iter().map(|p| (p.id, p.ty.clone())).collect();
    collect_types(&f.body, &mut binding_types);
    fn paths_for_param(
        ty: &Type,
        structs: &[StructDecl],
        parameter: usize,
        prefix: Vec<u32>,
        out: &mut HirProvTree,
    ) {
        match ty {
            Type::Reference { .. } => {
                out.insert(
                    prefix.clone(),
                    HirProv::ParamRefs(std::collections::BTreeSet::from([HirParamOrigin {
                        parameter,
                        path: prefix,
                    }])),
                );
            }
            Type::Struct(name) => {
                if let Some(decl) = structs.iter().find(|decl| decl.name == *name) {
                    for (index, field) in decl.fields.iter().enumerate() {
                        let mut path = prefix.clone();
                        path.push(index as u32);
                        paths_for_param(&field.ty, structs, parameter, path, out);
                    }
                }
            }
            _ => {}
        }
    }
    for (index, param) in f.params.iter().enumerate() {
        let mut tree = HirProvTree::new();
        paths_for_param(&param.ty, structs, index, Vec::new(), &mut tree);
        scopes[0].insert(param.id, tree);
    }
    fn join_scopes(
        left: &mut [HashMap<BindingId, HirProvTree>],
        right: &[HashMap<BindingId, HirProvTree>],
    ) {
        for (left_scope, right_scope) in left.iter_mut().zip(right) {
            for (binding, left_tree) in left_scope.iter_mut() {
                let Some(right_tree) = right_scope.get(binding) else {
                    continue;
                };
                let paths: std::collections::BTreeSet<_> =
                    left_tree.keys().chain(right_tree.keys()).cloned().collect();
                for path in paths {
                    if let Some(joined) =
                        join_hir_provenance(left_tree.get(&path), right_tree.get(&path))
                    {
                        left_tree.insert(path, joined);
                    }
                }
            }
        }
    }
    fn walk(
        block: &HirBlock,
        structs: &[StructDecl],
        binding_types: &HashMap<BindingId, Type>,
        summaries: &HirFunctionSummaries,
        scopes: &mut Vec<HashMap<BindingId, HirProvTree>>,
        returns: &mut Vec<HirProvTree>,
    ) {
        for stmt in &block.statements {
            match &stmt.kind {
                HirStmtKind::Let { binding, value } => {
                    let provenance = hir_expr_provenance(value, structs, scopes, summaries);
                    scopes.last_mut().unwrap().insert(binding.id, provenance);
                }
                HirStmtKind::Assign { target, value } => {
                    let value = hir_expr_provenance(value, structs, scopes, summaries);
                    if let Some(slot) = scopes
                        .iter_mut()
                        .rev()
                        .find_map(|scope| scope.get_mut(target))
                    {
                        *slot = value;
                    }
                }
                HirStmtKind::AssignField {
                    target,
                    fields,
                    value,
                } => {
                    let incoming = hir_expr_provenance(value, structs, scopes, summaries);
                    let target_ty = binding_types.get(target);
                    if let Some(tree) = scopes
                        .iter_mut()
                        .rev()
                        .find_map(|scope| scope.get_mut(target))
                    {
                        let through_reference = target_ty
                            .and_then(|ty| projected_type(ty, fields, structs, stmt.span).ok())
                            .is_some_and(|ty| matches!(ty, Type::Reference { .. }));
                        if !through_reference {
                            tree.retain(|path, _| !path.starts_with(fields));
                            for (suffix, prov) in incoming {
                                let mut path = fields.clone();
                                path.extend(suffix);
                                tree.insert(path, prov);
                            }
                        }
                    }
                }
                HirStmtKind::Return(Some(value)) => {
                    returns.push(hir_expr_provenance(value, structs, scopes, summaries))
                }
                HirStmtKind::If { yes, no, .. } => {
                    let mut left = scopes.clone();
                    let mut right = scopes.clone();
                    left.push(HashMap::new());
                    right.push(HashMap::new());
                    walk(yes, structs, binding_types, summaries, &mut left, returns);
                    walk(no, structs, binding_types, summaries, &mut right, returns);
                    left.pop();
                    right.pop();
                    join_scopes(scopes, &right);
                    join_scopes(scopes, &left);
                }
                HirStmtKind::Loop { body, .. } => {
                    let before = scopes.clone();
                    let mut state = before.clone();
                    let mut stabilized = false;
                    for _ in 0..=binding_types.len().saturating_add(1) {
                        let mut body_state = state.clone();
                        body_state.push(HashMap::new());
                        walk(
                            body,
                            structs,
                            binding_types,
                            summaries,
                            &mut body_state,
                            returns,
                        );
                        body_state.pop();
                        let mut joined = before.clone();
                        join_scopes(&mut joined, &body_state);
                        if joined == state {
                            stabilized = true;
                            break;
                        }
                        state = joined;
                    }
                    if !stabilized {
                        // Never use an intermediate loop state as proof of a safe origin.
                        // Widen every tracked reference path to local/unknown provenance.
                        for tree in state.iter_mut().flat_map(HashMap::values_mut) {
                            for provenance in tree.values_mut() {
                                if !matches!(provenance, HirProv::NonRef) {
                                    *provenance = HirProv::LocalRef;
                                }
                            }
                        }
                    }
                    *scopes = state;
                }
                _ => {}
            }
        }
    }
    let mut returns = Vec::new();
    walk(
        &f.body,
        structs,
        &binding_types,
        summaries,
        &mut scopes,
        &mut returns,
    );
    let mut output = HirProvTree::new();
    let mut paths = Vec::new();
    fn expected(ty: &Type, structs: &[StructDecl], prefix: Vec<u32>, out: &mut Vec<Vec<u32>>) {
        match ty {
            Type::Reference { .. } => out.push(prefix),
            Type::Struct(name) => {
                if let Some(decl) = structs.iter().find(|d| d.name == *name) {
                    for (i, field) in decl.fields.iter().enumerate() {
                        let mut path = prefix.clone();
                        path.push(i as u32);
                        expected(&field.ty, structs, path, out);
                    }
                }
            }
            _ => {}
        }
    }
    expected(&f.result, structs, Vec::new(), &mut paths);
    for path in paths {
        let mut joined = HirProv::NonRef;
        for returned in &returns {
            joined = match (
                joined,
                returned.get(&path).cloned().unwrap_or(HirProv::NonRef),
            ) {
                (HirProv::ParamRefs(mut a), HirProv::ParamRefs(b)) => {
                    a.extend(b);
                    HirProv::ParamRefs(a)
                }
                (HirProv::LocalRef, _) | (_, HirProv::LocalRef) => HirProv::LocalRef,
                (HirProv::NonRef, other) | (other, HirProv::NonRef) => other,
            };
        }
        output.insert(path, joined);
    }
    output
}

fn solve_hir_function_summaries(
    functions: &[HirFunction],
    structs: &[StructDecl],
) -> Result<HirFunctionSummaries, Diagnostic> {
    let mut summaries: HirFunctionSummaries = functions
        .iter()
        .filter(|f| hir_result_carries_reference(&f.result, structs))
        .map(|f| (f.name.clone(), HirProvTree::new()))
        .collect();
    // Monotone least-fixed-point iteration handles forward calls and recursive SCCs. Empty
    // summaries are bottom; recursion without a path to a parameter origin stays unresolved.
    let limit = functions
        .len()
        .saturating_mul(functions.len().max(1))
        .saturating_add(8);
    let mut stabilized = false;
    for _ in 0..limit {
        let next: HirFunctionSummaries = functions
            .iter()
            .filter(|f| hir_result_carries_reference(&f.result, structs))
            .map(|f| (f.name.clone(), hir_function_summary(f, structs, &summaries)))
            .collect();
        if next == summaries {
            stabilized = true;
            break;
        }
        summaries = next;
    }
    if !stabilized {
        if let Some(f) = functions
            .iter()
            .find(|f| hir_result_carries_reference(&f.result, structs))
        {
            return Err(diag(
                "VUE-REF-025",
                "summary provenance reference HIR tidak mencapai fixed point",
                f.span,
            ));
        }
    }
    Ok(summaries)
}

/// Return-path provenance summaries shared with HIR Perify. Each output reference path maps
/// to the exact parameter and reference-field path from which it may originate.
pub(crate) fn hir_call_reference_origins(
    functions: &[HirFunction],
    structs: &[StructDecl],
) -> Result<HirCallReferenceOrigins, Diagnostic> {
    let summaries = solve_hir_function_summaries(functions, structs)?;
    Ok(summaries
        .into_iter()
        .map(|(name, paths)| {
            let origins = paths
                .into_iter()
                .filter_map(|(path, provenance)| match provenance {
                    HirProv::ParamRefs(origins) if !origins.is_empty() => Some((
                        path,
                        origins
                            .into_iter()
                            .map(|origin| (origin.parameter, origin.path))
                            .collect(),
                    )),
                    HirProv::NonRef | HirProv::ParamRefs(_) | HirProv::LocalRef => None,
                })
                .collect();
            (name, origins)
        })
        .collect())
}

fn validate_hir_struct_return_origins(
    functions: &[HirFunction],
    structs: &[StructDecl],
) -> Result<(), Diagnostic> {
    let summaries = solve_hir_function_summaries(functions, structs)?;
    for f in functions
        .iter()
        .filter(|f| crate::contains_stored_reference(&f.result, structs))
    {
        let summary = summaries.get(&f.name).expect("summary initialized");
        fn expected_paths(
            ty: &Type,
            structs: &[StructDecl],
            prefix: Vec<u32>,
            output: &mut Vec<Vec<u32>>,
        ) {
            match ty {
                Type::Reference { .. } => output.push(prefix),
                Type::Struct(name) => {
                    if let Some(decl) = structs.iter().find(|decl| decl.name == *name) {
                        for (index, field) in decl.fields.iter().enumerate() {
                            let mut path = prefix.clone();
                            path.push(index as u32);
                            expected_paths(&field.ty, structs, path, output);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut paths = Vec::new();
        expected_paths(&f.result, structs, Vec::new(), &mut paths);
        if paths.is_empty()
            || paths.iter().any(|path| {
                !matches!(summary.get(path), Some(HirProv::ParamRefs(origins)) if !origins.is_empty())
            })
        {
            return Err(diag(
                "VUE-REF-025",
                "reference dalam Struct hasil fungsi HIR harus berasal dari parameter, bukan owner lokal atau origin yang tidak terbukti",
                f.span,
            ));
        }
    }
    Ok(())
}

fn verify_construct_loans(expr: &HirExpr, next: &mut u32) -> Result<(), Diagnostic> {
    match &expr.kind {
        HirExprKind::Construct { fields, .. } => {
            for (_, field) in fields {
                if let HirExprKind::Borrow { .. } = field.kind {
                    let Type::Reference { region, .. } = field.ty else {
                        return Err(diag(
                            "VUE-REF-022",
                            "borrow Struct field tidak memiliki tipe reference",
                            field.span,
                        ));
                    };
                    if region.0 != *next {
                        return Err(diag(
                            "VUE-HIR-038",
                            "LoanId reference field tidak deterministik atau tidak berurutan",
                            field.span,
                        ));
                    }
                    *next += 1;
                } else if matches!(field.kind, HirExprKind::Call { .. })
                    && matches!(field.ty, Type::Reference { .. })
                {
                    let Type::Reference { region, .. } = field.ty else {
                        unreachable!()
                    };
                    if region.0 != *next {
                        return Err(diag(
                            "VUE-HIR-038",
                            "LoanId hasil call pada field reference tidak berurutan",
                            field.span,
                        ));
                    }
                    *next += 1;
                    verify_construct_loans(field, next)?;
                } else {
                    verify_construct_loans(field, next)?;
                }
            }
        }
        HirExprKind::Move(inner)
        | HirExprKind::Unary { value: inner, .. }
        | HirExprKind::Deref(inner)
        | HirExprKind::Field { value: inner, .. } => verify_construct_loans(inner, next)?,
        HirExprKind::Call { args, .. } => {
            for arg in args {
                verify_construct_loans(arg, next)?;
            }
        }
        HirExprKind::Binary { left, right, .. } => {
            verify_construct_loans(left, next)?;
            verify_construct_loans(right, next)?;
        }
        _ => {}
    }
    Ok(())
}

/// Verifikasi identitas node/binding, lingkup, tipe, signature, dan struktur alur.
pub fn verify(m: &HirModule) -> Result<(), Diagnostic> {
    crate::validate_structs(&m.structs)?;
    let struct_names: HashSet<_> = m.structs.iter().map(|item| item.name.as_str()).collect();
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
    validate_hir_struct_return_origins(&m.functions, &m.structs)?;
    let call_origins = hir_call_reference_origins(&m.functions, &m.structs)?;
    for f in &m.functions {
        ins_node(f.id, f.span, &mut nodes)?;
        let mut scopes = vec![HashMap::new()];
        let mut names = HashSet::new();
        for p in &f.params {
            if let Type::Reference {
                referent, region, ..
            } = &p.ty
                && (region.0 < 0x8000_0000
                    || **referent == Type::Void
                    || matches!(**referent, Type::Reference { .. }))
            {
                return Err(diag(
                    "VUE-REF-015",
                    "parameter reference memerlukan region signature reserved dan referent langsung non-void",
                    p.span,
                ));
            }
            if p.ty == Type::Void {
                return Err(diag(
                    "VUE-TYPE-021",
                    "parameter fungsi tidak boleh bertipe void",
                    p.span,
                ));
            }
            if let Type::Reference { referent, .. } = &p.ty
                && let Type::Struct(name) = referent.as_ref()
                && !struct_names.contains(name.as_str())
            {
                return Err(diag(
                    "VUE-HIR-051",
                    format!("tipe struktur referent '{name}' tidak terdaftar di HIR"),
                    p.span,
                ));
            }
            if let Type::Struct(name) = &p.ty
                && !struct_names.contains(name.as_str())
            {
                return Err(diag(
                    "VUE-HIR-051",
                    format!("tipe struktur parameter '{name}' tidak terdaftar di HIR"),
                    p.span,
                ));
            }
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
        if let Type::Reference {
            kind,
            referent,
            region,
        } = &f.result
        {
            let parameter_types: Vec<_> = f
                .params
                .iter()
                .map(|parameter| parameter.ty.clone())
                .collect();
            let Some(origin) = crate::reference::resolve_return_origin(&f.result, &parameter_types)
            else {
                return Err(diag(
                    "VUE-REF-018",
                    "origin hasil reference harus menunjuk tepat satu parameter reference",
                    f.span,
                ));
            };
            let Type::Reference {
                kind: parameter_kind,
                referent: parameter_referent,
                region: parameter_region,
            } = &f.params[origin.parameter_index].ty
            else {
                unreachable!()
            };
            if region.0 < 0x8000_0000
                || region != parameter_region
                || kind != parameter_kind
                || referent != parameter_referent
            {
                return Err(diag(
                    "VUE-REF-019",
                    "kind, referent, atau region return tidak cocok dengan parameter origin",
                    f.span,
                ));
            }
            fn returns_origin(block: &HirBlock, parameter: BindingId) -> bool {
                block
                    .statements
                    .iter()
                    .all(|statement| match &statement.kind {
                        HirStmtKind::Return(Some(HirExpr {
                            kind: HirExprKind::Local(id),
                            ..
                        })) => *id == parameter,
                        HirStmtKind::Return(_) => false,
                        HirStmtKind::If { yes, no, .. } => {
                            returns_origin(yes, parameter) && returns_origin(no, parameter)
                        }
                        HirStmtKind::Loop { body, .. } => returns_origin(body, parameter),
                        _ => true,
                    })
            }
            if !returns_origin(&f.body, f.params[origin.parameter_index].id) {
                return Err(diag(
                    "VUE-REF-020",
                    "setiap jalur HIR harus langsung mengembalikan parameter origin yang sama",
                    f.span,
                ));
            }
        }
        if let Type::Struct(name) = &f.result
            && !struct_names.contains(name.as_str())
        {
            return Err(diag(
                "VUE-HIR-051",
                format!("tipe struktur hasil '{name}' tidak terdaftar di HIR"),
                f.span,
            ));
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
            &m.structs,
            &call_origins,
            &f.result,
            0,
            false,
        )?;
        verify_loan_ids(f)?;
        verify_reference_regions(f)?;
    }
    Ok(())
}
fn verify_reference_regions(function: &HirFunction) -> Result<(), Diagnostic> {
    let mut solver = crate::reference::RegionSolver::default();
    let mut parameter_regions = HashSet::new();
    for (index, param) in function.params.iter().enumerate() {
        if let Type::Reference { region, .. } = &param.ty {
            if !parameter_regions.insert(*region) {
                return Err(diag(
                    "VUE-REF-017",
                    "region parameter reference berulang",
                    param.span,
                ));
            }
            let origin = u32::MAX - index as u32;
            solver
                .declare(crate::reference::RegionDecl {
                    id: *region,
                    origin: crate::reference::RegionOrigin {
                        owner: origin,
                        loan: origin,
                    },
                    parent: None,
                })
                .map_err(|message| diag("VUE-REF-012", message, param.span))?;
        }
    }
    fn scan(
        block: &HirBlock,
        solver: &mut crate::reference::RegionSolver,
    ) -> Result<(), Diagnostic> {
        for statement in &block.statements {
            match &statement.kind {
                HirStmtKind::Let { binding, value } => {
                    if let Type::Reference { region, .. } = &binding.ty {
                        let Some(loan) = binding.loan_id else {
                            if matches!(value.kind, HirExprKind::Call { .. })
                                && value.ty == binding.ty
                            {
                                continue;
                            }
                            return Err(diag(
                                "VUE-REF-004",
                                "reference HIR tanpa loan origin atau call provenance",
                                binding.span,
                            ));
                        };
                        let origin = match &value.kind {
                            HirExprKind::Borrow { value, .. } => {
                                hir_place_root_binding(value).unwrap_or(binding.id)
                            }
                            _ => binding.id,
                        };
                        solver
                            .declare(crate::reference::RegionDecl {
                                id: *region,
                                origin: crate::reference::RegionOrigin {
                                    owner: origin,
                                    loan,
                                },
                                parent: None,
                            })
                            .map_err(|message| diag("VUE-REF-012", message, binding.span))?;
                    }
                }
                HirStmtKind::If { yes, no, .. } => {
                    scan(yes, solver)?;
                    scan(no, solver)?;
                }
                HirStmtKind::Loop { body, .. } => scan(body, solver)?,
                _ => {}
            }
        }
        Ok(())
    }
    scan(&function.body, &mut solver)
}

fn verify_loan_ids(function: &HirFunction) -> Result<(), Diagnostic> {
    fn block(
        body: &HirBlock,
        next: &mut HirLoanId,
        borrowers: &mut HashSet<BindingId>,
    ) -> Result<(), Diagnostic> {
        let borrowers_at_entry = borrowers.clone();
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
                        (false, None) => {
                            if matches!(value.kind, HirExprKind::Call { .. })
                                && let Type::Reference { region, .. } = binding.ty
                            {
                                if region.0 != *next {
                                    return Err(diag(
                                        "VUE-HIR-038",
                                        "LoanId hasil call reference tidak berurutan",
                                        stmt.span,
                                    ));
                                }
                                *next += 1;
                                borrowers.insert(binding.id);
                            }
                        }
                    }
                    verify_construct_loans(value, next)?;
                }
                HirStmtKind::Assign { value, .. } => {
                    verify_construct_loans(value, next)?;
                }
                HirStmtKind::AssignField { value, .. }
                | HirStmtKind::Expr(value)
                | HirStmtKind::Print(value)
                | HirStmtKind::PrintErr(value) => verify_construct_loans(value, next)?,
                HirStmtKind::LibraryCall { args, .. } => {
                    for arg in args {
                        verify_construct_loans(arg, next)?;
                    }
                }
                HirStmtKind::Return(Some(value)) => {
                    verify_construct_loans(value, next)?;
                }
                HirStmtKind::EndBorrow { binding } if !borrowers.contains(binding) => {
                    return Err(diag(
                        "VUE-HIR-039",
                        "vakh menunjuk binding yang bukan peminjam",
                        stmt.span,
                    ));
                }
                HirStmtKind::If { cond, yes, no } => {
                    verify_construct_loans(cond, next)?;
                    block(yes, next, borrowers)?;
                    block(no, next, borrowers)?;
                }
                HirStmtKind::Loop { cond, body } => {
                    verify_construct_loans(cond, next)?;
                    block(body, next, borrowers)?;
                }
                _ => {}
            }
        }
        borrowers.retain(|borrower| borrowers_at_entry.contains(borrower));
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
fn projected_type(
    base: &Type,
    indexes: &[u32],
    structs: &[StructDecl],
    span: Span,
) -> Result<Type, Diagnostic> {
    let mut ty = base.clone();
    for index in indexes {
        let Type::Struct(name) = &ty else {
            return Err(diag(
                "VUE-HIR-042",
                "proyeksi field pada tipe non-struktur HIR",
                span,
            ));
        };
        let decl = structs.iter().find(|d| d.name == *name).ok_or_else(|| {
            diag(
                "VUE-HIR-043",
                format!("struktur '{name}' tidak dikenal dalam HIR"),
                span,
            )
        })?;
        ty = decl
            .fields
            .get(*index as usize)
            .ok_or_else(|| diag("VUE-HIR-044", "indeks field HIR di luar batas", span))?
            .ty
            .clone();
    }
    Ok(ty)
}
fn compatible(e: &HirExpr, t: &Type) -> bool {
    e.ty == *t
        || crate::reference::parameter_compatible(&e.ty, t)
        || (*t == Type::I64 && matches!(e.kind, HirExprKind::Int(_)))
}
fn hir_place_root_binding(expression: &HirExpr) -> Option<crate::hir::BindingId> {
    match &expression.kind {
        HirExprKind::Local(id) => Some(*id),
        HirExprKind::Field { value, .. } | HirExprKind::Deref(value) => {
            hir_place_root_binding(value)
        }
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn verify_block(
    b: &HirBlock,
    scopes: &mut Vec<HashMap<BindingId, HirBinding>>,
    nodes: &mut HashSet<NodeId>,
    binds: &mut HashSet<BindingId>,
    sigs: &HashMap<String, Signature>,
    structs: &[StructDecl],
    call_origins: &HirCallReferenceOrigins,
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
                if b.ty == Type::Void {
                    return Err(diag(
                        "VUE-HIR-052",
                        "binding lokal HIR tidak boleh bertipe void",
                        b.span,
                    ));
                }
                if let Type::Reference {
                    kind,
                    referent,
                    region,
                } = &b.ty
                {
                    crate::reference::ReferenceType::new(*kind, (**referent).clone(), *region)
                        .map_err(|message| diag("VUE-REF-014", message, b.span))?;
                    if let Some(loan_id) = b.loan_id {
                        if region.0 != loan_id {
                            return Err(diag(
                                "VUE-REF-005",
                                "region reference tidak cocok dengan identitas loan binding",
                                b.span,
                            ));
                        }
                        let HirExprKind::Borrow {
                            mutable,
                            value: origin,
                        } = &value.kind
                        else {
                            return Err(diag(
                                "VUE-REF-006",
                                "reference HIR lokal harus berasal dari borrow terverifikasi",
                                value.span,
                            ));
                        };
                        if **referent != origin.ty
                            || (*kind == vie_syntax::ReferenceKind::Exclusive) != *mutable
                        {
                            return Err(diag(
                                "VUE-REF-007",
                                "kind atau referent reference tidak sesuai borrow origin",
                                value.span,
                            ));
                        }
                    } else {
                        let valid_return_alias = matches!(value.kind, HirExprKind::Call { .. })
                            && value.ty == b.ty
                            && matches!(value.ty, Type::Reference { region: returned_region, .. } if returned_region == *region);
                        if !valid_return_alias {
                            return Err(diag(
                                "VUE-REF-004",
                                "return reference lokal HIR harus mempertahankan provenance call tervalidasi",
                                b.span,
                            ));
                        }
                    }
                }
                if let HirExprKind::Borrow {
                    mutable: true,
                    value: borrowed,
                } = &value.kind
                    && matches!(borrowed.kind, HirExprKind::Field { .. })
                    && let Some(owner_id) = hir_place_root_binding(borrowed)
                    && !binding(scopes, owner_id, value.span)?.mutable
                {
                    return Err(diag(
                        "VUE-LOAN-017",
                        "vpinm memerlukan root field place yang dapat diubah",
                        value.span,
                    ));
                }
                verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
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
                verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
                let b = binding(scopes, *target, s.span)?;
                if !b.mutable
                    && !matches!(
                        b.ty,
                        Type::Reference {
                            kind: vie_syntax::ReferenceKind::Exclusive,
                            ..
                        }
                    )
                {
                    return Err(diag(
                        "VUE-HIR-009",
                        format!("binding '{}' tidak dapat diubah", b.name),
                        s.span,
                    ));
                }
                match &b.ty {
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        referent,
                        ..
                    } if compatible(value, referent) => {}
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    } => {
                        return Err(diag(
                            "VUE-REF-011",
                            "write melalui shared reference tidak diizinkan",
                            s.span,
                        ));
                    }
                    Type::Reference { .. } => {
                        return Err(diag(
                            "VUE-REF-010",
                            "tipe nilai write berbeda dari referent reference",
                            s.span,
                        ));
                    }
                    _ if compatible(value, &b.ty) => {}
                    _ => {
                        return Err(diag(
                            "VUE-HIR-010",
                            "tipe assignment HIR tidak sesuai binding",
                            s.span,
                        ));
                    }
                }
            }
            HirStmtKind::AssignField {
                target,
                fields,
                value,
            } => {
                let root = binding(scopes, *target, s.span)?;
                if !root.mutable {
                    return Err(diag(
                        "VUE-HIR-009",
                        format!("binding '{}' tidak dapat diubah", root.name),
                        s.span,
                    ));
                }
                let field_ty = projected_type(&root.ty, fields, structs, s.span)?;
                verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
                let replaces_reference = matches!(field_ty, Type::Reference { .. })
                    && crate::reference::parameter_compatible(&value.ty, &field_ty);
                let ty = match field_ty {
                    Type::Reference { .. } if replaces_reference => field_ty.clone(),
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    } => {
                        return Err(diag(
                            "VUE-REF-011",
                            "write melalui shared reference field tidak diizinkan",
                            s.span,
                        ));
                    }
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        referent,
                        ..
                    } => *referent,
                    other => other,
                };
                if !compatible(value, &ty) {
                    return Err(diag(
                        "VUE-HIR-010",
                        "tipe assignment field HIR tidak sesuai deklarasi",
                        s.span,
                    ));
                }
            }
            HirStmtKind::Return(e) => match e {
                Some(e) => {
                    verify_expr(e, scopes, nodes, sigs, structs, call_origins)?;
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
                verify_expr(e, scopes, nodes, sigs, structs, call_origins)?;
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
            HirStmtKind::Expr(e) => verify_expr(e, scopes, nodes, sigs, structs, call_origins)?,
            HirStmtKind::If { cond, yes, no } => {
                verify_expr(cond, scopes, nodes, sigs, structs, call_origins)?;
                if cond.ty != Type::Bool {
                    return Err(diag("VUE-HIR-013", "kondisi if HIR harus bool", cond.span));
                }
                verify_block(
                    yes,
                    scopes,
                    nodes,
                    binds,
                    sigs,
                    structs,
                    call_origins,
                    ret,
                    loops,
                    true,
                )?;
                verify_block(
                    no,
                    scopes,
                    nodes,
                    binds,
                    sigs,
                    structs,
                    call_origins,
                    ret,
                    loops,
                    true,
                )?
            }
            HirStmtKind::Loop { cond, body } => {
                verify_expr(cond, scopes, nodes, sigs, structs, call_origins)?;
                if cond.ty != Type::Bool {
                    return Err(diag(
                        "VUE-HIR-014",
                        "kondisi loop HIR harus bool",
                        cond.span,
                    ));
                }
                verify_block(
                    body,
                    scopes,
                    nodes,
                    binds,
                    sigs,
                    structs,
                    call_origins,
                    ret,
                    loops + 1,
                    true,
                )?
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
                    verify_expr(e, scopes, nodes, sigs, structs, call_origins)?;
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
    structs: &[StructDecl],
    call_origins: &HirCallReferenceOrigins,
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
            let local = binding(scopes, *id, e.span)?;
            if local.ty != e.ty {
                return Err(diag(
                    "VUE-HIR-019",
                    "tipe binding HIR tidak konsisten",
                    e.span,
                ));
            }
            if let Type::Reference { region, .. } = &e.ty
                && local.loan_id.is_some()
                && local.loan_id != Some(region.0)
            {
                return Err(diag(
                    "VUE-REF-008",
                    "region reference tidak lagi terikat pada loan origin lokal",
                    e.span,
                ));
            }
        }
        HirExprKind::Construct { name, fields } => {
            let decl = structs.iter().find(|d| d.name == *name).ok_or_else(|| {
                diag(
                    "VUE-HIR-043",
                    format!("struktur '{name}' tidak terdaftar di HIR"),
                    e.span,
                )
            })?;
            if e.ty != Type::Struct(name.clone()) || fields.len() != decl.fields.len() {
                return Err(diag(
                    "VUE-HIR-047",
                    "konstruksi struktur HIR tidak sesuai deklarasi",
                    e.span,
                ));
            }
            let mut seen = HashSet::new();
            for (index, value) in fields {
                let field = decl.fields.get(*index as usize).ok_or_else(|| {
                    diag(
                        "VUE-HIR-050",
                        "indeks field initializer HIR berada di luar deklarasi",
                        value.span,
                    )
                })?;
                if !seen.insert(*index) {
                    return Err(diag(
                        "VUE-HIR-050",
                        "indeks field initializer HIR digunakan lebih dari sekali",
                        value.span,
                    ));
                }
                verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
                if let Type::Reference { kind, .. } = &field.ty
                    && *kind == vie_syntax::ReferenceKind::Exclusive
                    && !matches!(
                        value.kind,
                        HirExprKind::Borrow { .. }
                            | HirExprKind::Move(_)
                            | HirExprKind::Call { .. }
                    )
                {
                    return Err(diag(
                        "VUE-REF-022",
                        "exclusive reference field HIR harus berasal dari vpinm, vlih, atau hasil call",
                        value.span,
                    ));
                }
                if !(compatible(value, &field.ty)
                    || crate::reference::parameter_compatible(&value.ty, &field.ty))
                {
                    return Err(diag(
                        "VUE-HIR-046",
                        format!("initializer '{}' bertipe salah", field.name),
                        value.span,
                    ));
                }
            }
            if seen.len() != decl.fields.len() {
                return Err(diag(
                    "VUE-HIR-047",
                    "initializer HIR tidak mengisi setiap field tepat satu kali",
                    e.span,
                ));
            }
        }
        HirExprKind::Field { value, index } => {
            verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
            let ty = projected_type(&value.ty, &[*index], structs, e.span)?;
            if e.ty != ty {
                return Err(diag(
                    "VUE-HIR-044",
                    "tipe field access HIR tidak konsisten",
                    e.span,
                ));
            }
        }
        HirExprKind::Deref(value) => {
            verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
            let Type::Reference { referent, .. } = &value.ty else {
                return Err(diag(
                    "VUE-REF-009",
                    "dereference HIR memerlukan nilai bertipe reference",
                    value.span,
                ));
            };
            if e.ty != **referent {
                return Err(diag(
                    "VUE-REF-010",
                    "tipe hasil dereference berbeda dari referent type",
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
                verify_expr(&args[0], scopes, nodes, sigs, structs, call_origins)?;
                if args[0].ty != Type::Bool {
                    return Err(diag(
                        "VUE-HIR-039",
                        "kondisi assertion HIR harus bool",
                        args[0].span,
                    ));
                }
            } else {
                let sig = sigs
                    .get(name)
                    .cloned()
                    .or_else(|| crate::builtin_signature(name))
                    .ok_or_else(|| {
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
                let mut passed_regions = Vec::new();
                for (a, t) in args.iter().zip(&sig.params) {
                    verify_expr(a, scopes, nodes, sigs, structs, call_origins)?;
                    let compatible_reference = if matches!(t, Type::Reference { .. }) {
                        // The expression may select a reference stored in a Struct,
                        // move that Struct/field, or return a reference from a call.
                        // Its concrete origin is checked by HIR provenance and Perify;
                        // restricting this to `Local` loses that path information
                        // before those checks can validate it.
                        crate::reference::parameter_compatible(&a.ty, t)
                    } else {
                        compatible(a, t)
                    };
                    if !compatible_reference {
                        return Err(diag(
                            "VUE-HIR-022",
                            "tipe argumen atau mutability reference tidak sesuai signature HIR",
                            a.span,
                        ));
                    }
                    if matches!(t, Type::Reference { .. }) {
                        passed_regions.extend(hir_call_argument_regions(a, call_origins, structs));
                    }
                }
                if crate::reference::conflicting_arguments(&passed_regions) {
                    return Err(diag(
                        "VUE-REF-016",
                        "satu loan tidak boleh diteruskan ke parameter yang aliasnya konflik",
                        e.span,
                    ));
                }
                let mut expected_result = sig.result.clone();
                if let Some(origin) =
                    crate::reference::resolve_return_origin(&sig.result, &sig.params)
                    && let Type::Reference { region, .. } = &mut expected_result
                    && let Type::Reference {
                        region: actual_region,
                        ..
                    } = args[origin.parameter_index].ty
                {
                    *region = actual_region;
                }
                if e.ty != expected_result
                    && !crate::reference::parameter_compatible(&e.ty, &expected_result)
                {
                    return Err(diag(
                        "VUE-HIR-023",
                        "tipe/provenance hasil panggilan tidak sesuai origin signature",
                        e.span,
                    ));
                }
            }
        }
        HirExprKind::Unary { op, value } => {
            verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
            let t = match op {
                UnaryOp::Neg if matches!(value.ty, Type::I32 | Type::I64 | Type::F64) => {
                    value.ty.clone()
                }
                UnaryOp::Not if value.ty == Type::Bool => Type::Bool,
                UnaryOp::Deref => {
                    return Err(diag(
                        "VUE-HIR-024",
                        "deref harus menjadi node HIR bertipe khusus",
                        e.span,
                    ));
                }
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
        HirExprKind::Move(v) => {
            verify_expr(v, scopes, nodes, sigs, structs, call_origins)?;
            if e.ty != v.ty {
                return Err(diag(
                    "VUE-HIR-026",
                    "tipe move berbeda dari nilai asal",
                    e.span,
                ));
            }
        }
        HirExprKind::Borrow { mutable, value } => {
            verify_expr(value, scopes, nodes, sigs, structs, call_origins)?;
            if hir_place_root_binding(value).is_none() {
                return Err(diag(
                    "VUE-REF-022",
                    "origin borrow HIR harus berupa binding atau proyeksi field yang teridentifikasi",
                    value.span,
                ));
            }
            match &e.ty {
                Type::Reference { kind, referent, .. }
                    if **referent == value.ty
                        && (*kind == vie_syntax::ReferenceKind::Exclusive) == *mutable => {}
                Type::Reference { .. } => {
                    return Err(diag(
                        "VUE-REF-007",
                        "kind atau referent reference tidak sesuai borrow origin",
                        e.span,
                    ));
                }
                _ if e.ty == value.ty => {}
                _ => {
                    return Err(diag(
                        "VUE-HIR-026",
                        "tipe borrow berbeda dari nilai asal",
                        e.span,
                    ));
                }
            }
        }
        HirExprKind::Binary { op, left, right } => {
            verify_expr(left, scopes, nodes, sigs, structs, call_origins)?;
            verify_expr(right, scopes, nodes, sigs, structs, call_origins)?;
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

fn hir_call_argument_regions(
    expr: &HirExpr,
    summaries: &HirCallReferenceOrigins,
    structs: &[StructDecl],
) -> Vec<(vie_syntax::RegionId, vie_syntax::ReferenceKind)> {
    fn at(
        expr: &HirExpr,
        path: &[u32],
        summaries: &HirCallReferenceOrigins,
        structs: &[StructDecl],
    ) -> Vec<(vie_syntax::RegionId, vie_syntax::ReferenceKind)> {
        match &expr.kind {
            HirExprKind::Move(value) => return at(value, path, summaries, structs),
            HirExprKind::Field { value, index } => {
                let mut projected = Vec::with_capacity(path.len() + 1);
                projected.push(*index);
                projected.extend_from_slice(path);
                return at(value, &projected, summaries, structs);
            }
            HirExprKind::Construct { fields, .. } if !path.is_empty() => {
                return fields
                    .iter()
                    .find(|(index, _)| index == &path[0])
                    .map(|(_, value)| at(value, &path[1..], summaries, structs))
                    .unwrap_or_default();
            }
            HirExprKind::Call { name, args } => {
                if let Some(origins) = summaries.get(name).and_then(|summary| summary.get(path)) {
                    return origins
                        .iter()
                        .filter_map(|(parameter, argument_path)| {
                            args.get(*parameter).map(|arg| (arg, argument_path))
                        })
                        .flat_map(|(arg, argument_path)| at(arg, argument_path, summaries, structs))
                        .collect();
                }
            }
            _ => {}
        }
        projected_type(&expr.ty, path, structs, expr.span)
            .ok()
            .and_then(|ty| match ty {
                Type::Reference { kind, region, .. } => Some(vec![(region, kind)]),
                _ => None,
            })
            .unwrap_or_default()
    }
    at(expr, &[], summaries, structs)
}

/// Adapter sementara menuju AST yang masih digunakan generator LLVM.
pub fn to_ast(m: &HirModule) -> Result<Program, Diagnostic> {
    let mut functions = Vec::with_capacity(m.functions.len());
    for f in &m.functions {
        let mut names = HashMap::new();
        let mut types = HashMap::new();
        for p in &f.params {
            names.insert(p.id, p.name.clone());
            types.insert(p.id, p.ty.clone());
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
            body: block_ast(&f.body, &mut names, &mut types, &m.structs)?,
            span: f.span,
        });
    }
    Ok(Program {
        modul: m.modul.clone(),
        imports: m.imports.clone(),
        structs: m.structs.clone(),
        functions,
    })
}
fn block_ast(
    b: &HirBlock,
    names: &mut HashMap<BindingId, String>,
    types: &mut HashMap<BindingId, Type>,
    structs: &[StructDecl],
) -> Result<Vec<Stmt>, Diagnostic> {
    let mut out = Vec::with_capacity(b.statements.len());
    for s in &b.statements {
        let kind = match &s.kind {
            HirStmtKind::Let { binding, value } => {
                names.insert(binding.id, binding.name.clone());
                types.insert(binding.id, binding.ty.clone());
                Stmt::Let {
                    name: binding.name.clone(),
                    mutable: binding.mutable,
                    ty: Some(binding.ty.clone()),
                    value: expr_ast(value, names, structs)?,
                    span: s.span,
                }
            }
            HirStmtKind::Assign { target, value } => Stmt::Assign {
                name: lookup_id(names, *target, s.span)?,
                value: expr_ast(value, names, structs)?,
                span: s.span,
            },
            HirStmtKind::AssignField {
                target,
                fields,
                value,
            } => {
                let root = lookup_id(names, *target, s.span)?;
                let mut ty = types.get(target).cloned().ok_or_else(|| {
                    diag(
                        "VUE-HIR-048",
                        "tipe binding field tidak tersedia pada adapter",
                        s.span,
                    )
                })?;
                let mut field_names = Vec::new();
                for index in fields {
                    let Type::Struct(struct_name) = ty else {
                        return Err(diag(
                            "VUE-HIR-048",
                            "field assignment HIR melewati tipe non-struktur",
                            s.span,
                        ));
                    };
                    let decl = structs
                        .iter()
                        .find(|d| d.name == struct_name)
                        .ok_or_else(|| {
                            diag(
                                "VUE-HIR-048",
                                format!("struktur '{struct_name}' tidak ditemukan pada adapter"),
                                s.span,
                            )
                        })?;
                    let field = decl.fields.get(*index as usize).ok_or_else(|| {
                        diag("VUE-HIR-048", "indeks field di luar deklarasi", s.span)
                    })?;
                    field_names.push(field.name.clone());
                    ty = field.ty.clone();
                }
                Stmt::AssignField {
                    root,
                    fields: field_names,
                    value: expr_ast(value, names, structs)?,
                    span: s.span,
                }
            }
            HirStmtKind::Return(e) => Stmt::Return(
                e.as_ref()
                    .map(|e| expr_ast(e, names, structs))
                    .transpose()?,
                s.span,
            ),
            HirStmtKind::Print(e) => Stmt::Print(expr_ast(e, names, structs)?, s.span),
            HirStmtKind::PrintErr(e) => Stmt::PrintErr(expr_ast(e, names, structs)?, s.span),
            HirStmtKind::If { cond, yes, no } => {
                let mut yes_names = names.clone();
                let mut no_names = names.clone();
                Stmt::If {
                    cond: expr_ast(cond, names, structs)?,
                    yes: block_ast(yes, &mut yes_names, &mut types.clone(), structs)?,
                    no: block_ast(no, &mut no_names, &mut types.clone(), structs)?,
                    span: s.span,
                }
            }
            HirStmtKind::Loop { cond, body } => {
                let mut body_names = names.clone();
                Stmt::While {
                    cond: expr_ast(cond, names, structs)?,
                    body: block_ast(body, &mut body_names, &mut types.clone(), structs)?,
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
                    .map(|e| expr_ast(e, names, structs))
                    .collect::<Result<_, _>>()?,
                span: s.span,
            },
            HirStmtKind::Expr(e) => Stmt::Expr(expr_ast(e, names, structs)?, s.span),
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
fn expr_ast(
    e: &HirExpr,
    names: &HashMap<BindingId, String>,
    structs: &[StructDecl],
) -> Result<Expr, Diagnostic> {
    Ok(match &e.kind {
        HirExprKind::Int(n) => Expr::Int(*n, e.span),
        HirExprKind::Float(n) => Expr::Float(*n, e.span),
        HirExprKind::Text(s) => Expr::Text(s.clone(), e.span),
        HirExprKind::Character(c) => Expr::Character(*c, e.span),
        HirExprKind::Bool(b) => Expr::Bool(*b, e.span),
        HirExprKind::Local(id) => Expr::Name(lookup_id(names, *id, e.span)?, e.span),
        HirExprKind::Construct { name, fields } => {
            let decl = structs.iter().find(|d| d.name == *name).ok_or_else(|| {
                diag(
                    "VUE-HIR-048",
                    format!("struktur '{name}' tidak ditemukan pada adapter"),
                    e.span,
                )
            })?;
            Expr::Struct {
                name: name.clone(),
                fields: fields
                    .iter()
                    .map(|(index, value)| {
                        let field = decl.fields.get(*index as usize).ok_or_else(|| {
                            diag(
                                "VUE-HIR-050",
                                "indeks field HIR di luar deklarasi pada adapter AST",
                                value.span,
                            )
                        })?;
                        Ok((field.name.clone(), expr_ast(value, names, structs)?))
                    })
                    .collect::<Result<_, Diagnostic>>()?,
                span: e.span,
            }
        }
        HirExprKind::Deref(value) => Expr::Unary {
            op: UnaryOp::Deref,
            value: Box::new(expr_ast(value, names, structs)?),
            span: e.span,
        },
        HirExprKind::Field { value, index } => {
            let Type::Struct(name) = &value.ty else {
                return Err(diag(
                    "VUE-HIR-048",
                    "field access HIR melewati tipe non-struktur",
                    e.span,
                ));
            };
            let decl = structs.iter().find(|d| d.name == *name).ok_or_else(|| {
                diag(
                    "VUE-HIR-048",
                    format!("struktur '{name}' tidak ditemukan pada adapter"),
                    e.span,
                )
            })?;
            let field = decl
                .fields
                .get(*index as usize)
                .ok_or_else(|| diag("VUE-HIR-048", "indeks field HIR di luar deklarasi", e.span))?;
            Expr::Field {
                value: Box::new(expr_ast(value, names, structs)?),
                name: field.name.clone(),
                span: e.span,
            }
        }
        HirExprKind::Call { name, args } => Expr::Call(
            name.clone(),
            args.iter()
                .map(|e| expr_ast(e, names, structs))
                .collect::<Result<_, _>>()?,
            e.span,
        ),
        HirExprKind::Unary { op, value } => Expr::Unary {
            op: *op,
            value: Box::new(expr_ast(value, names, structs)?),
            span: e.span,
        },
        HirExprKind::Move(v) => Expr::Move {
            value: Box::new(expr_ast(v, names, structs)?),
            span: e.span,
        },
        HirExprKind::Borrow { mutable, value } => Expr::Borrow {
            mutable: *mutable,
            value: Box::new(expr_ast(value, names, structs)?),
            span: e.span,
        },
        HirExprKind::Binary { op, left, right } => Expr::Binary {
            op: *op,
            left: Box::new(expr_ast(left, names, structs)?),
            right: Box::new(expr_ast(right, names, structs)?),
            span: e.span,
        },
    })
}

#[cfg(test)]
mod provenance_join_tests {
    use super::{HirParamOrigin, HirProv, join_hir_provenance};
    use std::collections::BTreeSet;

    #[test]
    fn a_missing_reference_path_is_not_a_parameter_origin_proof() {
        let origin = HirProv::ParamRefs(BTreeSet::from([HirParamOrigin {
            parameter: 1,
            path: vec![2, 0],
        }]));
        assert_eq!(
            join_hir_provenance(Some(&origin), None),
            Some(HirProv::LocalRef)
        );
    }

    #[test]
    fn joining_branch_parameter_origins_preserves_both_identity_paths() {
        let first = HirProv::ParamRefs(BTreeSet::from([HirParamOrigin {
            parameter: 0,
            path: vec![0],
        }]));
        let second = HirProv::ParamRefs(BTreeSet::from([HirParamOrigin {
            parameter: 1,
            path: vec![1],
        }]));
        assert_eq!(
            join_hir_provenance(Some(&first), Some(&second)),
            Some(HirProv::ParamRefs(BTreeSet::from([
                HirParamOrigin {
                    parameter: 0,
                    path: vec![0],
                },
                HirParamOrigin {
                    parameter: 1,
                    path: vec![1],
                },
            ])))
        );
    }
}
