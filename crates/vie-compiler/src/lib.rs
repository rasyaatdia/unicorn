//! Pipeline semantik, Perify, IR, optimasi, dan backend native LLVM.
use std::collections::{HashMap, HashSet};
pub mod hir;
mod llvm_hir;
mod perify;
pub mod reference;
pub use hir::{
    BindingId, HirBinding, HirBlock, HirExpr, HirExprKind, HirFunction, HirLoanId, HirModule,
    HirStmt, HirStmtKind, NodeId,
};
use std::fmt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);
use vie_syntax::{BinaryOp, Expr, Function, Program, Stmt, StructDecl, Type, UnaryOp};

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub kode: &'static str,
    pub pesan: String,
    pub baris: usize,
    pub kolom: usize,
}
impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}[{}] baris {}:{}: {}",
            if self.kode.starts_with("VUE-PERIFY") {
                "Perify"
            } else {
                "galat"
            },
            self.kode,
            self.baris,
            self.kolom,
            self.pesan
        )
    }
}
#[derive(Clone, Debug)]
pub struct Signature {
    pub params: Vec<Type>,
    pub result: Type,
}
#[derive(Clone, Debug)]
pub struct IrFunction {
    pub source: Function,
    pub signature: Signature,
}
#[derive(Clone, Debug)]
pub struct IrModule {
    /// AST adapter sementara untuk backend yang sedang dimigrasikan.
    pub functions: Vec<IrFunction>,
    /// HIR tervalidasi yang menurunkan program ke optimizer/backend.
    pub hir: HirModule,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerifyShadowMismatch {
    pub function: String,
    pub klasifikasi: &'static str,
    pub ast_accepted: bool,
    pub hir_accepted: bool,
    pub ast_diagnostic: Option<(String, usize, usize)>,
    pub hir_diagnostic: Option<(String, usize, usize)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PerifyShadowReport {
    pub functions: usize,
    pub ast_accepted: usize,
    pub hir_accepted: usize,
    pub false_acceptances: usize,
    pub false_rejections: usize,
    pub matching_traces: usize,
    pub mismatches: Vec<PerifyShadowMismatch>,
}

/// Menjalankan Perify AST dan HIR secara independen, lalu membandingkan keputusan,
/// diagnostic ternormalisasi, event CFG, state ownership, dan state loan.
#[cfg(not(feature = "strict-hir"))]
pub fn perify_shadow(program: &Program) -> Result<PerifyShadowReport, Diagnostic> {
    let sigs = signatures(program)?;
    let hir = hir::lower(program, &sigs)?;
    hir::verify(&hir)?;
    let reference_origins = hir::hir_call_reference_origins(&hir.functions, &hir.structs)?;
    let mut report = PerifyShadowReport {
        functions: program.functions.len(),
        ..Default::default()
    };
    for source in &program.functions {
        let lowered = hir
            .functions
            .iter()
            .find(|function| function.name == source.name)
            .expect("HIR memiliki fungsi yang sama");
        let (ast, hir_result) = perify::compare_ast_hir_with_layout_and_origins(
            source,
            lowered,
            &program.structs,
            &sigs,
            &reference_origins,
        );
        report.ast_accepted += usize::from(ast.accepted);
        report.hir_accepted += usize::from(hir_result.accepted);
        if ast.accepted != hir_result.accepted {
            if hir_result.accepted {
                report.false_acceptances += 1;
            } else {
                report.false_rejections += 1;
            }
            report.mismatches.push(PerifyShadowMismatch {
                function: source.name.clone(),
                klasifikasi: if ast.accepted {
                    "HIR analyzer defect"
                } else {
                    "HIR false rejection"
                },
                ast_accepted: ast.accepted,
                hir_accepted: hir_result.accepted,
                ast_diagnostic: ast.diagnostic,
                hir_diagnostic: hir_result.diagnostic,
            });
        } else if ast.diagnostic != hir_result.diagnostic {
            let same_code = ast.diagnostic.as_ref().map(|item| &item.0)
                == hir_result.diagnostic.as_ref().map(|item| &item.0);
            report.mismatches.push(PerifyShadowMismatch {
                function: source.name.clone(),
                klasifikasi: if same_code {
                    "diagnostic normalization mismatch"
                } else {
                    "HIR analyzer defect"
                },
                ast_accepted: ast.accepted,
                hir_accepted: hir_result.accepted,
                ast_diagnostic: ast.diagnostic,
                hir_diagnostic: hir_result.diagnostic,
            });
        } else if ast.trace == hir_result.trace {
            report.matching_traces += 1;
        } else {
            let events_differ = ast
                .trace
                .iter()
                .zip(&hir_result.trace)
                .any(|(left, right)| {
                    let event_field = |line: &str| {
                        line.split(" events=[")
                            .nth(1)
                            .and_then(|tail| tail.split("] owner_in=").next())
                            .map(str::to_owned)
                    };
                    event_field(left) != event_field(right)
                });
            report.mismatches.push(PerifyShadowMismatch {
                function: source.name.clone(),
                klasifikasi: if events_differ {
                    "HIR lowering information loss"
                } else {
                    "HIR analyzer defect"
                },
                ast_accepted: ast.accepted,
                hir_accepted: hir_result.accepted,
                ast_diagnostic: ast.diagnostic,
                hir_diagnostic: hir_result.diagnostic,
            });
        }
    }
    Ok(report)
}

fn diag(code: &'static str, msg: impl Into<String>, span: vie_syntax::Span) -> Diagnostic {
    Diagnostic {
        kode: code,
        pesan: msg.into(),
        baris: span.baris,
        kolom: span.kolom,
    }
}
#[cfg(not(feature = "strict-hir"))]
fn signatures(p: &Program) -> Result<HashMap<String, Signature>, Diagnostic> {
    let mut m = HashMap::new();
    for f in &p.functions {
        if f.name == "pastikan" {
            return Err(diag(
                "VUE-SEM-012",
                "nama fungsi 'pastikan' dicadangkan untuk assertion",
                f.span,
            ));
        }
        let s = Signature {
            params: f.params.iter().map(|x| x.ty.clone()).collect(),
            result: f.result.clone(),
        };
        if m.insert(f.name.clone(), s).is_some() {
            return Err(diag(
                "VUE-SEM-001",
                format!("fungsi '{}' dideklarasikan lebih dari sekali", f.name),
                f.span,
            ));
        }
    }
    if !m.contains_key("utama") {
        return Err(diag(
            "VUE-SEM-002",
            "fungsi entry point 'utama' tidak ditemukan",
            Default::default(),
        ));
    }
    let main = &m["utama"];
    if !main.params.is_empty() || main.result != Type::Void {
        return Err(diag(
            "VUE-SEM-003",
            "entry point harus utama() hasil void",
            Default::default(),
        ));
    }
    Ok(m)
}

#[cfg(not(feature = "strict-hir"))]
pub fn compile(p: &Program) -> Result<IrModule, Diagnostic> {
    validate_structs(&p.structs)?;
    let sigs = signatures(p)?;
    validate_signature_types(p, &p.structs)?;
    let mut ir = Vec::new();
    for f in &p.functions {
        let mut env = HashMap::new();
        for x in &f.params {
            if env
                .insert(x.name.clone(), (x.ty.clone(), true, false))
                .is_some()
            {
                return Err(diag(
                    "VUE-SEM-004",
                    format!("parameter '{}' berulang", x.name),
                    x.span,
                ));
            }
        }
        let mut nama_scope = env.keys().cloned().collect::<HashSet<_>>();
        check_block(
            &f.body,
            &mut env,
            &sigs,
            &p.structs,
            &f.result,
            0,
            &mut nama_scope,
        )?;
        if f.result != Type::Void && !block_returns(&f.body) {
            return Err(diag(
                "VUE-SEM-011",
                "tidak semua jalur fungsi mengembalikan nilai",
                f.span,
            ));
        }
        ir.push(IrFunction {
            source: f.clone(),
            signature: sigs[&f.name].clone(),
        })
    }
    let hir = hir::lower(p, &sigs)?;
    hir::verify(&hir)?;
    // Shadow mode: AST tetap menjadi keputusan produksi, sementara HIR dianalisis
    // langsung dan trace keduanya tersedia melalui `perify_shadow` untuk pengujian.
    let hir_result = perify::analyze_hir_program(&hir.functions, &hir.structs);
    for source in &p.functions {
        let ast_result = perify::analyze_with_layout(source, &p.structs, &sigs);
        // Hasil HIR direkam untuk pemeriksaan shadow, sementara AST tetap menjadi
        // keputusan produksi sampai oracle differential memenuhi kriteria migrasi.
        let _shadow_decision = (ast_result.is_ok(), hir_result.as_ref().map(|_| ()).is_ok());
        ast_result?;
    }
    let adapted = hir::to_ast(&hir)?;
    for f in adapted.functions {
        let name = f.name.clone();
        let Some(item) = ir.iter_mut().find(|item| item.source.name == name) else {
            return Err(diag(
                "VUE-HIR-034",
                format!("fungsi '{name}' tidak dapat dipulihkan dari HIR"),
                f.span,
            ));
        };
        item.source = f;
    }
    let module = IrModule { functions: ir, hir };
    verify_ir(&module)?;
    let optimized = optimize(module);
    verify_ir(&optimized)?;
    Ok(optimized)
}

/// Compiler jalur HIR untuk mode ketat: AST hanya masukan parser/lowering; semantic
/// analysis, Perify, verifikasi, folding, dan codegen berjalan pada HIR.
#[cfg(feature = "strict-hir")]
pub fn compile(p: &Program) -> Result<IrModule, Diagnostic> {
    validate_structs(&p.structs)?;
    if let Some(function) = p.functions.iter().find(|f| f.name == "pastikan") {
        return Err(diag(
            "VUE-SEM-012",
            "nama fungsi 'pastikan' dicadangkan untuk assertion",
            function.span,
        ));
    }
    let mut sigs = HashMap::new();
    for function in &p.functions {
        sigs.insert(
            function.name.clone(),
            Signature {
                params: function
                    .params
                    .iter()
                    .map(|parameter| parameter.ty.clone())
                    .collect(),
                result: function.result.clone(),
            },
        );
    }
    let mut hir = hir::lower(p, &sigs)?;
    hir::verify(&hir)?;
    if !hir
        .functions
        .iter()
        .any(|function| function.name == "utama")
    {
        return Err(diag(
            "VUE-SEM-002",
            "fungsi entry point 'utama' tidak ditemukan",
            Default::default(),
        ));
    }
    if let Some(main) = hir
        .functions
        .iter()
        .find(|function| function.name == "utama")
        && (!main.params.is_empty() || main.result != Type::Void)
    {
        return Err(diag(
            "VUE-SEM-003",
            "entry point harus utama() hasil void",
            main.span,
        ));
    }
    perify::analyze_hir_program(&hir.functions, &hir.structs)?;
    for function in &mut hir.functions {
        fold_hir_block(&mut function.body);
    }
    hir::verify(&hir)?;
    Ok(IrModule {
        functions: Vec::new(),
        hir,
    })
}

fn validate_structs(structs: &[StructDecl]) -> Result<(), Diagnostic> {
    let mut defs = HashMap::new();
    for item in structs {
        if defs.insert(item.name.as_str(), item).is_some() {
            return Err(diag(
                "VUE-STRUCT-001",
                format!("struktur '{}' dideklarasikan lebih dari sekali", item.name),
                item.span,
            ));
        }
        let mut fields = HashSet::new();
        for field in &item.fields {
            if !fields.insert(field.name.as_str()) {
                return Err(diag(
                    "VUE-STRUCT-002",
                    format!(
                        "field '{}' berulang pada struktur '{}'",
                        field.name, item.name
                    ),
                    field.span,
                ));
            }
            if let Type::Reference { referent, .. } = &field.ty
                && (**referent == Type::Void || matches!(**referent, Type::Reference { .. }))
            {
                return Err(diag(
                    "VUE-REF-021",
                    "field reference memerlukan referent langsung non-void dan non-reference",
                    field.span,
                ));
            }
            if field.ty == Type::Void {
                return Err(diag(
                    "VUE-STRUCT-003",
                    "field void tidak didukung",
                    field.span,
                ));
            }
        }
    }
    for item in structs {
        for field in &item.fields {
            let struct_type = match &field.ty {
                Type::Struct(name) => Some(name),
                Type::Reference { referent, .. } => match referent.as_ref() {
                    Type::Struct(name) => Some(name),
                    _ => None,
                },
                _ => None,
            };
            if let Some(name) = struct_type
                && !defs.contains_key(name.as_str())
            {
                return Err(diag(
                    "VUE-STRUCT-004",
                    format!("tipe struktur '{name}' tidak dikenal"),
                    field.span,
                ));
            }
        }
    }
    fn cycle(
        name: &str,
        defs: &HashMap<&str, &StructDecl>,
        active: &mut HashSet<String>,
        done: &mut HashSet<String>,
    ) -> bool {
        if done.contains(name) {
            return false;
        }
        if !active.insert(name.to_owned()) {
            return true;
        }
        if let Some(item) = defs.get(name) {
            for field in &item.fields {
                if let Type::Struct(dep) = &field.ty
                    && cycle(dep, defs, active, done)
                {
                    return true;
                }
            }
        }
        active.remove(name);
        done.insert(name.to_owned());
        false
    }
    let (mut active, mut done) = (HashSet::new(), HashSet::new());
    for name in defs.keys() {
        if cycle(name, &defs, &mut active, &mut done) {
            let item = defs[name];
            return Err(diag(
                "VUE-STRUCT-005",
                format!("field struktur membentuk siklus berukuran tak terbatas di '{name}'"),
                item.span,
            ));
        }
    }
    Ok(())
}
pub(crate) fn contains_stored_reference(ty: &Type, structs: &[StructDecl]) -> bool {
    match ty {
        Type::Struct(name) => structs
            .iter()
            .find(|item| item.name == *name)
            .is_some_and(|item| {
                item.fields.iter().any(|field| {
                    matches!(field.ty, Type::Reference { .. })
                        || contains_stored_reference(&field.ty, structs)
                })
            }),
        _ => false,
    }
}

#[cfg(not(feature = "strict-hir"))]
#[allow(clippy::enum_variant_names)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum AstProv {
    NonRef,
    ParamRef,
    LocalRef,
}

#[cfg(not(feature = "strict-hir"))]
fn ast_expr_provenance(
    expr: &Expr,
    structs: &[StructDecl],
    scopes: &[HashMap<String, AstProv>],
) -> AstProv {
    fn lookup_prov(scopes: &[HashMap<String, AstProv>], name: &str) -> AstProv {
        scopes
            .iter()
            .rev()
            .find_map(|s| s.get(name).copied())
            .unwrap_or(AstProv::NonRef)
    }
    fn deref_root_is_param(expr: &Expr, scopes: &[HashMap<String, AstProv>]) -> bool {
        match expr {
            Expr::Unary {
                op: vie_syntax::UnaryOp::Deref,
                value,
                ..
            } => ast_expr_provenance(value, &[], scopes) == AstProv::ParamRef,
            Expr::Field { value, .. } => deref_root_is_param(value, scopes),
            _ => false,
        }
    }
    match expr {
        Expr::Name(name, _) => lookup_prov(scopes, name),
        Expr::Move { value, .. } | Expr::Field { value, .. } => {
            ast_expr_provenance(value, structs, scopes)
        }
        Expr::Borrow { value, .. } => {
            if deref_root_is_param(value, scopes) {
                AstProv::ParamRef
            } else {
                AstProv::LocalRef
            }
        }
        Expr::Struct { name, fields, .. } => {
            let Some(decl) = structs.iter().find(|s| s.name == *name) else {
                return AstProv::LocalRef;
            };
            let mut has_ref = false;
            for (field_name, field_expr) in fields {
                let Some(field) = decl.fields.iter().find(|f| f.name == *field_name) else {
                    return AstProv::LocalRef;
                };
                if matches!(field.ty, Type::Reference { .. })
                    || contains_stored_reference(&field.ty, structs)
                {
                    has_ref = true;
                    if ast_expr_provenance(field_expr, structs, scopes) != AstProv::ParamRef {
                        return AstProv::LocalRef;
                    }
                }
            }
            if has_ref {
                AstProv::ParamRef
            } else {
                AstProv::NonRef
            }
        }
        Expr::Call(_, args, _) => {
            let mut has_param_ref = false;
            for arg in args {
                match ast_expr_provenance(arg, structs, scopes) {
                    AstProv::LocalRef => return AstProv::LocalRef,
                    AstProv::ParamRef => has_param_ref = true,
                    AstProv::NonRef => {}
                }
            }
            if has_param_ref {
                AstProv::ParamRef
            } else {
                AstProv::NonRef
            }
        }
        _ => AstProv::NonRef,
    }
}

#[cfg(not(feature = "strict-hir"))]
fn validate_ast_struct_return_origins(
    function: &Function,
    structs: &[StructDecl],
) -> Result<(), Diagnostic> {
    if !contains_stored_reference(&function.result, structs) {
        return Ok(());
    }
    let has_ref_param = function.params.iter().any(|p| {
        matches!(p.ty, Type::Reference { .. }) || contains_stored_reference(&p.ty, structs)
    });
    if !has_ref_param {
        return Err(diag(
            "VUE-REF-025",
            "Struct yang menyimpan reference tidak boleh dikembalikan tanpa parameter origin",
            function.span,
        ));
    }
    let mut scopes = vec![HashMap::new()];
    for param in &function.params {
        let prov = if matches!(param.ty, Type::Reference { .. })
            || contains_stored_reference(&param.ty, structs)
        {
            AstProv::ParamRef
        } else {
            AstProv::NonRef
        };
        scopes[0].insert(param.name.clone(), prov);
    }
    fn join_scopes(left: &mut [HashMap<String, AstProv>], right: &[HashMap<String, AstProv>]) {
        for (l_scope, r_scope) in left.iter_mut().zip(right.iter()) {
            for (name, l_prov) in l_scope.iter_mut() {
                let r_prov = r_scope.get(name).copied().unwrap_or(AstProv::NonRef);
                if *l_prov != r_prov {
                    *l_prov = if *l_prov == AstProv::LocalRef || r_prov == AstProv::LocalRef {
                        AstProv::LocalRef
                    } else {
                        AstProv::NonRef
                    };
                }
            }
        }
    }
    fn walk_stmts(
        stmts: &[Stmt],
        structs: &[StructDecl],
        scopes: &mut Vec<HashMap<String, AstProv>>,
    ) -> Result<(), Diagnostic> {
        for stmt in stmts {
            match stmt {
                Stmt::Let { name, value, .. } => {
                    let prov = ast_expr_provenance(value, structs, scopes);
                    scopes.last_mut().unwrap().insert(name.clone(), prov);
                }
                Stmt::Assign { name, value, .. } => {
                    let prov = ast_expr_provenance(value, structs, scopes);
                    if let Some(slot) = scopes.iter_mut().rev().find_map(|s| s.get_mut(name)) {
                        *slot = prov;
                    }
                }
                Stmt::Return(Some(expr), span) => {
                    if ast_expr_provenance(expr, structs, scopes) != AstProv::ParamRef {
                        return Err(diag(
                            "VUE-REF-025",
                            "reference dalam Struct hasil fungsi harus berasal dari parameter, bukan owner lokal",
                            *span,
                        ));
                    }
                }
                Stmt::If { yes, no, .. } => {
                    let mut no_scopes = scopes.clone();
                    scopes.push(HashMap::new());
                    walk_stmts(yes, structs, scopes)?;
                    scopes.pop();
                    no_scopes.push(HashMap::new());
                    walk_stmts(no, structs, &mut no_scopes)?;
                    no_scopes.pop();
                    join_scopes(scopes, &no_scopes);
                }
                Stmt::While { body, .. } => {
                    let pre_scopes = scopes.clone();
                    scopes.push(HashMap::new());
                    walk_stmts(body, structs, scopes)?;
                    scopes.pop();
                    join_scopes(scopes, &pre_scopes);
                }
                _ => {}
            }
        }
        Ok(())
    }
    walk_stmts(&function.body, structs, &mut scopes)
}

#[cfg(not(feature = "strict-hir"))]
fn validate_signature_types(program: &Program, structs: &[StructDecl]) -> Result<(), Diagnostic> {
    let names: HashSet<_> = structs.iter().map(|s| s.name.as_str()).collect();
    for function in &program.functions {
        validate_ast_struct_return_origins(function, structs)?;
        for param in &function.params {
            if let Type::Reference {
                referent, region, ..
            } = &param.ty
            {
                if region.0 < 0x8000_0000
                    || **referent == Type::Void
                    || matches!(**referent, Type::Reference { .. })
                {
                    return Err(diag(
                        "VUE-REF-015",
                        "parameter reference memerlukan region signature reserved dan referent langsung non-void",
                        param.span,
                    ));
                }
                if let Type::Struct(name) = referent.as_ref()
                    && !names.contains(name.as_str())
                {
                    return Err(diag(
                        "VUE-STRUCT-004",
                        format!("tipe struktur referent '{name}' tidak dikenal"),
                        param.span,
                    ));
                }
            }
            if param.ty == Type::Void {
                return Err(diag(
                    "VUE-TYPE-021",
                    "parameter fungsi tidak boleh bertipe void",
                    param.span,
                ));
            }
            if let Type::Struct(name) = &param.ty
                && !names.contains(name.as_str())
            {
                return Err(diag(
                    "VUE-STRUCT-004",
                    format!("tipe struktur '{name}' tidak dikenal"),
                    param.span,
                ));
            }
        }
        if let Type::Reference {
            kind,
            referent,
            region,
        } = &function.result
        {
            let parameter_types: Vec<_> = function
                .params
                .iter()
                .map(|param| param.ty.clone())
                .collect();
            let Some(origin) =
                crate::reference::resolve_return_origin(&function.result, &parameter_types)
            else {
                return Err(diag(
                    "VUE-REF-018",
                    "origin hasil reference harus menunjuk tepat satu parameter reference",
                    function.span,
                ));
            };
            let parameter = &function.params[origin.parameter_index];
            let Type::Reference {
                kind: parameter_kind,
                referent: parameter_referent,
                region: parameter_region,
            } = &parameter.ty
            else {
                return Err(diag(
                    "VUE-REF-018",
                    "origin return bukan parameter reference",
                    function.span,
                ));
            };
            if region.0 < 0x8000_0000
                || region != parameter_region
                || kind != parameter_kind
                || referent != parameter_referent
            {
                return Err(diag(
                    "VUE-REF-019",
                    "kind, referent, atau region return tidak cocok dengan parameter origin",
                    function.span,
                ));
            }
            fn returns_only_origin(body: &[Stmt], name: &str) -> bool {
                body.iter().all(|statement| match statement {
                    Stmt::Return(Some(Expr::Name(returned, _)), _) => returned == name,
                    Stmt::Return(_, _) => false,
                    Stmt::If { yes, no, .. } => {
                        returns_only_origin(yes, name) && returns_only_origin(no, name)
                    }
                    Stmt::While { body, .. } => returns_only_origin(body, name),
                    _ => true,
                })
            }
            if !returns_only_origin(&function.body, &parameter.name) {
                return Err(diag(
                    "VUE-REF-020",
                    "setiap jalur harus langsung mengembalikan parameter reference origin yang sama",
                    function.span,
                ));
            }
        }
        if let Type::Struct(name) = &function.result
            && !names.contains(name.as_str())
        {
            return Err(diag(
                "VUE-STRUCT-004",
                format!("tipe struktur '{name}' tidak dikenal"),
                function.span,
            ));
        }
    }
    Ok(())
}
#[cfg(not(feature = "strict-hir"))]
fn struct_field<'a>(
    ty: &Type,
    name: &str,
    structs: &'a [StructDecl],
    span: vie_syntax::Span,
) -> Result<&'a vie_syntax::StructField, Diagnostic> {
    let Type::Struct(struct_name) = ty else {
        return Err(diag(
            "VUE-STRUCT-006",
            format!("field '{name}' diakses pada tipe non-struktur {ty:?}"),
            span,
        ));
    };
    structs
        .iter()
        .find(|s| s.name == *struct_name)
        .and_then(|s| s.fields.iter().find(|f| f.name == name))
        .ok_or_else(|| {
            diag(
                "VUE-STRUCT-007",
                format!("field '{name}' tidak ditemukan pada struktur '{struct_name}'"),
                span,
            )
        })
}
#[cfg(not(feature = "strict-hir"))]
fn struct_path_type(
    mut ty: Type,
    fields: &[String],
    structs: &[StructDecl],
    span: vie_syntax::Span,
) -> Result<Type, Diagnostic> {
    for name in fields {
        ty = struct_field(&ty, name, structs, span)?.ty.clone();
    }
    Ok(ty)
}
#[cfg(not(feature = "strict-hir"))]
fn compatible(expr: &Expr, got: &Type, expected: &Type) -> bool {
    if let Type::Reference { kind, referent, .. } = expected {
        return match got {
            Type::Reference {
                kind: got_kind,
                referent: got_referent,
                ..
            } => got_kind == kind && **got_referent == **referent,
            _ => matches!(expr, Expr::Borrow { mutable, .. }
                if **referent == *got && (*kind == vie_syntax::ReferenceKind::Exclusive) == *mutable),
        };
    }
    got == expected || (*expected == Type::I64 && matches!(expr, Expr::Int(..)))
}
#[cfg(not(feature = "strict-hir"))]
fn block_returns(body: &[Stmt]) -> bool {
    match body.last() {
        Some(Stmt::Return(..)) => true,
        Some(Stmt::If { yes, no, .. }) => block_returns(yes) && block_returns(no),
        _ => false,
    }
}
#[cfg(not(feature = "strict-hir"))]
fn ast_place_root_name(expression: &Expr) -> Option<&str> {
    match expression {
        Expr::Name(name, _) => Some(name),
        Expr::Field { value, .. } => ast_place_root_name(value),
        _ => None,
    }
}

#[cfg(not(feature = "strict-hir"))]
fn check_block(
    body: &[Stmt],
    env: &mut HashMap<String, (Type, bool, bool)>,
    sigs: &HashMap<String, Signature>,
    structs: &[StructDecl],
    ret: &Type,
    loops: u32,
    nama_scope: &mut HashSet<String>,
) -> Result<(), Diagnostic> {
    for s in body {
        match s {
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                span,
            } => {
                if let Expr::Borrow {
                    mutable: true,
                    value: borrowed,
                    span: borrow_span,
                } = value
                    && let Some(owner) = ast_place_root_name(borrowed)
                    && !env
                        .get(owner)
                        .is_some_and(|(_, mutable, moved)| *mutable && !*moved)
                {
                    return Err(diag(
                        "VUE-LOAN-017",
                        format!(
                            "vpinm memerlukan root place yang dapat diubah dan masih hidup: '{owner}'"
                        ),
                        *borrow_span,
                    ));
                }
                let vt = expr_type(value, env, sigs, structs)?;
                let declared = ty.clone().unwrap_or(vt.clone());
                if declared == Type::Void {
                    return Err(diag(
                        "VUE-TYPE-017",
                        "binding tidak boleh bertipe void",
                        *span,
                    ));
                }
                if let (
                    Type::Reference { kind, referent, .. },
                    Expr::Borrow {
                        mutable: borrow_mutable,
                        ..
                    },
                ) = (&declared, value)
                    && (**referent != vt
                        || (*kind == vie_syntax::ReferenceKind::Exclusive) != *borrow_mutable)
                {
                    return Err(diag(
                        "VUE-REF-007",
                        "kind atau referent reference tidak sesuai borrow origin",
                        *span,
                    ));
                }
                if !compatible(value, &vt, &declared) {
                    return Err(diag(
                        "VUE-TYPE-001",
                        format!("nilai bertipe {vt:?}, deklarasi meminta {declared:?}"),
                        *span,
                    ));
                }
                if !nama_scope.insert(name.clone()) {
                    return Err(diag(
                        "VUE-SEM-005",
                        format!("nama '{name}' sudah dideklarasikan pada scope ini"),
                        *span,
                    ));
                }
                // Scope turunan boleh menutupi nama induk; env branch/loop bersifat lokal.
                env.insert(name.clone(), (declared, *mutable, false));
            }
            Stmt::Assign { name, value, span } => {
                let Some((ty, mutable, moved)) = env.get(name).cloned() else {
                    return Err(diag(
                        "VUE-SEM-006",
                        format!("nama '{name}' tidak dikenal"),
                        *span,
                    ));
                };
                if moved {
                    return Err(diag(
                        "VUE-PERIFY-001",
                        format!("penggunaan '{name}' setelah pemindahan kepemilikan"),
                        *span,
                    ));
                }
                let exclusive_reference = matches!(
                    ty,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        ..
                    }
                );
                if !mutable && !exclusive_reference {
                    return Err(diag(
                        "VUE-TYPE-002",
                        format!("binding '{name}' immutable; gunakan 'ubah'"),
                        *span,
                    ));
                }
                let rhs = expr_type(value, env, sigs, structs)?;
                let expected = match &ty {
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    } => {
                        return Err(diag(
                            "VUE-REF-011",
                            "write melalui shared reference tidak diizinkan",
                            *span,
                        ));
                    }
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        referent,
                        ..
                    } => referent.as_ref(),
                    _ => &ty,
                };
                if !compatible(value, &rhs, expected) {
                    return Err(diag(
                        "VUE-TYPE-003",
                        format!("assignment bertipe {rhs:?}, target bertipe {expected:?}"),
                        *span,
                    ));
                }
            }
            Stmt::AssignField {
                root,
                fields,
                value,
                span,
            } => {
                let Some((root_ty, mutable, moved)) = env.get(root).cloned() else {
                    return Err(diag(
                        "VUE-SEM-006",
                        format!("nama '{root}' tidak dikenal"),
                        *span,
                    ));
                };
                if moved {
                    return Err(diag(
                        "VUE-PERIFY-001",
                        format!("penggunaan '{root}' setelah pemindahan kepemilikan"),
                        *span,
                    ));
                }
                if !mutable {
                    return Err(diag(
                        "VUE-TYPE-002",
                        format!("binding '{root}' immutable; gunakan 'ubah'"),
                        *span,
                    ));
                }
                let field_ty = struct_path_type(root_ty, fields, structs, *span)?;
                let got = expr_type(value, env, sigs, structs)?;
                let replaces_reference = matches!(field_ty, Type::Reference { .. })
                    && compatible(value, &got, &field_ty);
                let expected = match field_ty {
                    Type::Reference { .. } if replaces_reference => field_ty.clone(),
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
                if !compatible(value, &got, &expected) {
                    return Err(diag(
                        "VUE-TYPE-003",
                        format!("field assignment bertipe {got:?}, target bertipe {expected:?}"),
                        *span,
                    ));
                }
            }
            Stmt::Return(e, sp) => match (e, ret) {
                (None, Type::Void) => {}
                (Some(x), r) => {
                    let t = expr_type(x, env, sigs, structs)?;
                    if !compatible(x, &t, r) {
                        return Err(diag(
                            "VUE-TYPE-004",
                            format!("nilai kembalian bertipe {t:?}, fungsi meminta {r:?}"),
                            *sp,
                        ));
                    }
                }
                _ => {
                    return Err(diag(
                        "VUE-TYPE-005",
                        "fungsi non-void harus mengembalikan nilai",
                        *sp,
                    ));
                }
            },
            Stmt::Print(e, span) | Stmt::PrintErr(e, span) => {
                let ty = expr_type(e, env, sigs, structs)?;
                if !matches!(
                    ty,
                    Type::I32 | Type::I64 | Type::F64 | Type::Bool | Type::Text | Type::Char
                ) {
                    return Err(diag(
                        "VUE-TYPE-018",
                        "nilai ini tidak dapat dicetak ke stream",
                        *span,
                    ));
                }
            }
            Stmt::LibraryCall {
                module,
                operation,
                args,
                span,
            } => {
                let intrinsic = vie_stdlib::cari(module, operation).ok_or_else(|| {
                    diag(
                        "VUE-SEM-010",
                        format!("operasi pustaka {module}.{operation} belum tersedia"),
                        *span,
                    )
                })?;
                if args.len() != intrinsic.signature().parameter.len() {
                    return Err(diag(
                        "VUE-TYPE-015",
                        format!("{module}.{operation} menerima dua argumen"),
                        *span,
                    ));
                }
                for e in args {
                    if expr_type(e, env, sigs, structs)? != Type::I32 {
                        return Err(diag(
                            "VUE-TYPE-016",
                            "operasi mtk bootstrap menerima argumen i32",
                            *span,
                        ));
                    }
                }
            }
            Stmt::If {
                cond,
                yes,
                no,
                span,
            } => {
                if expr_type(cond, env, sigs, structs)? != Type::Bool {
                    return Err(diag(
                        "VUE-TYPE-006",
                        "kondisi 'jika' harus bertipe bool",
                        *span,
                    ));
                }
                let mut a = env.clone();
                let mut nama_a = HashSet::new();
                check_block(yes, &mut a, sigs, structs, ret, loops, &mut nama_a)?;
                let mut b = env.clone();
                let mut nama_b = HashSet::new();
                check_block(no, &mut b, sigs, structs, ret, loops, &mut nama_b)?;
            }
            Stmt::While { cond, body, span } => {
                if expr_type(cond, env, sigs, structs)? != Type::Bool {
                    return Err(diag(
                        "VUE-TYPE-007",
                        "kondisi 'selama' harus bertipe bool",
                        *span,
                    ));
                }
                let mut e = env.clone();
                let mut nama_loop = HashSet::new();
                check_block(body, &mut e, sigs, structs, ret, loops + 1, &mut nama_loop)?
            }
            Stmt::Break(sp) | Stmt::Continue(sp) => {
                if loops == 0 {
                    return Err(diag(
                        "VUE-SEM-007",
                        "hentikan/lanjutkan hanya sah di dalam perulangan",
                        *sp,
                    ));
                }
            }
            Stmt::EndBorrow { name, span } => {
                if !env.contains_key(name) {
                    return Err(diag(
                        "VUE-LOAN-001",
                        format!("loan '{name}' tidak dikenal"),
                        *span,
                    ));
                }
            }
            Stmt::Expr(e, _) => {
                expr_type(e, env, sigs, structs)?;
            }
        }
    }
    Ok(())
}
#[cfg(not(feature = "strict-hir"))]
fn expr_type(
    e: &Expr,
    env: &HashMap<String, (Type, bool, bool)>,
    sigs: &HashMap<String, Signature>,
    structs: &[StructDecl],
) -> Result<Type, Diagnostic> {
    Ok(match e {
        Expr::Int(n, _) => {
            if i32::try_from(*n).is_ok() {
                Type::I32
            } else {
                Type::I64
            }
        }
        Expr::Float(_, _) => Type::F64,
        Expr::Text(_, _) => Type::Text,
        Expr::Character(_, _) => Type::Char,
        Expr::Bool(_, _) => Type::Bool,
        Expr::Name(n, sp) => {
            let Some((t, _, moved)) = env.get(n) else {
                return Err(diag(
                    "VUE-SEM-008",
                    format!("nama '{n}' tidak dikenal"),
                    *sp,
                ));
            };
            if *moved {
                return Err(diag(
                    "VUE-PERIFY-001",
                    format!("penggunaan '{n}' setelah kepemilikan dipindahkan"),
                    *sp,
                ));
            }
            t.clone()
        }
        Expr::Struct { name, fields, span } => {
            let decl = structs.iter().find(|s| s.name == *name).ok_or_else(|| {
                diag(
                    "VUE-STRUCT-004",
                    format!("struktur '{name}' tidak dikenal"),
                    *span,
                )
            })?;
            let mut seen = HashSet::new();
            for (field_name, value) in fields {
                if !seen.insert(field_name.as_str()) {
                    return Err(diag(
                        "VUE-STRUCT-008",
                        format!("initializer field '{field_name}' berulang"),
                        *span,
                    ));
                }
                let field = decl
                    .fields
                    .iter()
                    .find(|f| f.name == *field_name)
                    .ok_or_else(|| {
                        diag(
                            "VUE-STRUCT-007",
                            format!("field '{field_name}' tidak ditemukan pada struktur '{name}'"),
                            *span,
                        )
                    })?;
                let got = expr_type(value, env, sigs, structs)?;
                if matches!(
                    field.ty,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        ..
                    }
                ) && !matches!(
                    value,
                    Expr::Borrow { .. } | Expr::Move { .. } | Expr::Call(..)
                ) {
                    return Err(diag(
                        "VUE-REF-022",
                        "exclusive reference field harus diinisialisasi dari vpinm, vlih, atau hasil call",
                        *span,
                    ));
                }
                if !compatible(value, &got, &field.ty) {
                    return Err(diag(
                        "VUE-TYPE-001",
                        format!(
                            "initializer '{}' bertipe {got:?}, field meminta {:?}",
                            field.name, field.ty
                        ),
                        *span,
                    ));
                }
            }
            if fields.len() != decl.fields.len() {
                return Err(diag(
                    "VUE-STRUCT-009",
                    format!(
                        "struktur '{name}' memerlukan semua {} field",
                        decl.fields.len()
                    ),
                    *span,
                ));
            }
            Type::Struct(name.clone())
        }
        Expr::Field { value, name, span } => {
            let base = expr_type(value, env, sigs, structs)?;
            struct_field(&base, name, structs, *span)?.ty.clone()
        }
        Expr::Call(n, args, sp) => {
            if n == "vout" {
                if args.len() != 1 {
                    return Err(diag(
                        "VUE-TYPE-008",
                        "vout menerima tepat satu argumen",
                        *sp,
                    ));
                }
                let t = expr_type(&args[0], env, sigs, structs)?;
                if !matches!(
                    t,
                    Type::I32 | Type::I64 | Type::F64 | Type::Bool | Type::Text | Type::Char
                ) {
                    return Err(diag("VUE-TYPE-009", "tipe ini belum dapat dicetak", *sp));
                }
                Type::Void
            } else if n == "pastikan" {
                if args.len() != 1 {
                    return Err(diag(
                        "VUE-TYPE-019",
                        "pastikan menerima tepat satu kondisi",
                        *sp,
                    ));
                }
                if expr_type(&args[0], env, sigs, structs)? != Type::Bool {
                    return Err(diag(
                        "VUE-TYPE-020",
                        "kondisi pastikan harus bertipe bool",
                        *sp,
                    ));
                }
                Type::Void
            } else {
                let sig = sigs
                    .get(n)
                    .cloned()
                    .or_else(|| builtin_signature(n))
                    .ok_or_else(|| {
                        diag("VUE-SEM-009", format!("fungsi '{n}' tidak dikenal"), *sp)
                    })?;
                if args.len() != sig.params.len() {
                    return Err(diag(
                        "VUE-TYPE-010",
                        format!("fungsi '{n}' meminta {} argumen", sig.params.len()),
                        *sp,
                    ));
                }
                for (a, t) in args.iter().zip(&sig.params) {
                    let got = expr_type(a, env, sigs, structs)?;
                    let call_compatible = if matches!(t, Type::Reference { .. }) {
                        crate::reference::parameter_compatible(&got, t)
                    } else {
                        compatible(a, &got, t)
                    };
                    if !call_compatible {
                        return Err(diag(
                            "VUE-TYPE-011",
                            format!("argumen bertipe {got:?}, diminta {t:?}"),
                            *sp,
                        ));
                    }
                }
                let mut passed_regions = Vec::new();
                for (arg, parameter) in args.iter().zip(&sig.params) {
                    if !matches!(parameter, Type::Reference { .. }) {
                        continue;
                    }
                    if let Type::Reference { kind, region, .. } =
                        expr_type(arg, env, sigs, structs)?
                    {
                        passed_regions.push((region, kind));
                    }
                }
                if crate::reference::conflicting_arguments(&passed_regions) {
                    return Err(diag(
                        "VUE-REF-016",
                        "satu loan tidak boleh diteruskan ke parameter yang aliasnya konflik",
                        *sp,
                    ));
                }
                let mut result = sig.result.clone();
                if let Some(origin) =
                    crate::reference::resolve_return_origin(&sig.result, &sig.params)
                    && let Type::Reference { region, .. } = &mut result
                    && let Type::Reference {
                        region: actual_region,
                        ..
                    } = expr_type(&args[origin.parameter_index], env, sigs, structs)?
                {
                    *region = actual_region;
                }
                result
            }
        }
        Expr::Move { value, .. } | Expr::Borrow { value, .. } => {
            expr_type(value, env, sigs, structs)?
        }
        Expr::Unary { op, value, span } => {
            let t = expr_type(value, env, sigs, structs)?;
            match op {
                UnaryOp::Neg if matches!(t, Type::I32 | Type::I64 | Type::F64) => t,
                UnaryOp::Not if t == Type::Bool => Type::Bool,
                UnaryOp::Deref => match t {
                    Type::Reference { referent, .. } => *referent,
                    _ => {
                        return Err(diag(
                            "VUE-REF-009",
                            "dereference memerlukan reference type",
                            *span,
                        ));
                    }
                },
                _ => {
                    return Err(diag(
                        "VUE-TYPE-012",
                        "operator unary tidak cocok dengan tipe operand",
                        *span,
                    ));
                }
            }
        }
        Expr::Binary {
            op,
            left,
            right,
            span,
        } => {
            let a = expr_type(left, env, sigs, structs)?;
            let b = expr_type(right, env, sigs, structs)?;
            if a != b {
                return Err(diag(
                    "VUE-TYPE-013",
                    format!("operand berbeda tipe: {a:?} dan {b:?}"),
                    *span,
                ));
            }
            match op {
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div | BinaryOp::Mod
                    if matches!(a, Type::I32 | Type::I64 | Type::F64) =>
                {
                    a
                }
                BinaryOp::Eq | BinaryOp::Ne if a != Type::Void && !matches!(a, Type::Struct(_)) => {
                    Type::Bool
                }
                BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
                    if matches!(a, Type::I32 | Type::I64 | Type::F64) =>
                {
                    Type::Bool
                }
                BinaryOp::And | BinaryOp::Or if a == Type::Bool => Type::Bool,
                _ => {
                    return Err(diag(
                        "VUE-TYPE-014",
                        "operator tidak didukung untuk tipe operand",
                        *span,
                    ));
                }
            }
        }
    })
}

/// Memverifikasi HIR, adapter sementara, dan konsistensi signature fungsi.
pub fn verify_ir(m: &IrModule) -> Result<(), Diagnostic> {
    hir::verify(&m.hir)?;
    let adapted = hir::to_ast(&m.hir)?;
    if adapted.functions.len() != m.functions.len() {
        return Err(diag(
            "VUE-IR-003",
            "jumlah fungsi adapter tidak sesuai HIR",
            Default::default(),
        ));
    }
    for expected in &adapted.functions {
        let Some(actual) = m.functions.iter().find(|f| f.source.name == expected.name) else {
            return Err(diag(
                "VUE-IR-004",
                format!("fungsi '{}' tidak ada pada adapter IR", expected.name),
                expected.span,
            ));
        };
        if actual.source != *expected
            || actual.signature.params
                != expected
                    .params
                    .iter()
                    .map(|p| p.ty.clone())
                    .collect::<Vec<_>>()
            || actual.signature.result != expected.result
        {
            return Err(diag(
                "VUE-IR-005",
                format!("adapter fungsi '{}' berbeda dari HIR", expected.name),
                expected.span,
            ));
        }
    }
    let mut names = std::collections::HashSet::new();
    for f in &m.functions {
        if !names.insert(&f.source.name) {
            return Err(diag(
                "VUE-IR-001",
                "nama fungsi ganda dalam IR",
                f.source.span,
            ));
        }
        if f.signature.params.len() != f.source.params.len() {
            return Err(diag(
                "VUE-IR-002",
                "signature IR tidak sesuai AST",
                f.source.span,
            ));
        }
    }
    Ok(())
}
/// Optimasi konstan pada HIR; mempertahankan ekspresi yang tidak dapat dilipat.
pub fn optimize(mut m: IrModule) -> IrModule {
    for f in &mut m.hir.functions {
        fold_hir_block(&mut f.body);
    }
    let Ok(adapted) = hir::to_ast(&m.hir) else {
        return m;
    };
    for f in adapted.functions {
        if let Some(item) = m
            .functions
            .iter_mut()
            .find(|item| item.source.name == f.name)
        {
            item.source = f;
        }
    }
    m
}
fn fold_hir_block(block: &mut HirBlock) {
    for stmt in &mut block.statements {
        match &mut stmt.kind {
            HirStmtKind::Let { value, .. }
            | HirStmtKind::Assign { value, .. }
            | HirStmtKind::AssignField { value, .. }
            | HirStmtKind::Print(value)
            | HirStmtKind::PrintErr(value)
            | HirStmtKind::Expr(value) => fold_hir_expr(value),
            HirStmtKind::Return(Some(value)) => fold_hir_expr(value),
            HirStmtKind::If { cond, yes, no } => {
                fold_hir_expr(cond);
                fold_hir_block(yes);
                fold_hir_block(no);
            }
            HirStmtKind::Loop { cond, body } => {
                fold_hir_expr(cond);
                fold_hir_block(body);
            }
            HirStmtKind::LibraryCall { args, .. } => {
                for arg in args {
                    fold_hir_expr(arg);
                }
            }
            _ => {}
        }
    }
    if let Some(index) = block
        .statements
        .iter()
        .position(|stmt| hir_stmt_terminates_block(&stmt.kind))
    {
        block.statements.truncate(index + 1);
    }
}

fn hir_stmt_terminates_block(kind: &HirStmtKind) -> bool {
    match kind {
        HirStmtKind::Return(_) | HirStmtKind::Break | HirStmtKind::Continue => true,
        HirStmtKind::If { yes, no, .. } => hir_block_terminates(yes) && hir_block_terminates(no),
        _ => false,
    }
}

fn hir_block_terminates(block: &HirBlock) -> bool {
    block
        .statements
        .last()
        .is_some_and(|stmt| hir_stmt_terminates_block(&stmt.kind))
}

fn fold_hir_expr(expr: &mut HirExpr) {
    match &mut expr.kind {
        HirExprKind::Unary { op, value } => {
            fold_hir_expr(value);
            let folded = match (&value.kind, op, &expr.ty) {
                (HirExprKind::Int(value), UnaryOp::Neg, Type::I32) => {
                    Some(HirExprKind::Int((*value as i32).wrapping_neg() as i64))
                }
                (HirExprKind::Int(value), UnaryOp::Neg, Type::I64) => {
                    Some(HirExprKind::Int(value.wrapping_neg()))
                }
                (HirExprKind::Bool(value), UnaryOp::Not, Type::Bool) => {
                    Some(HirExprKind::Bool(!value))
                }
                _ => None,
            };
            if let Some(folded) = folded {
                expr.kind = folded;
            }
        }
        HirExprKind::Move(value) | HirExprKind::Borrow { value, .. } => fold_hir_expr(value),
        HirExprKind::Call { args, .. } => {
            for arg in args {
                fold_hir_expr(arg);
            }
        }
        HirExprKind::Construct { fields, .. } => {
            for (_, value) in fields {
                fold_hir_expr(value);
            }
        }
        HirExprKind::Field { value, .. } => fold_hir_expr(value),
        HirExprKind::Binary { op, left, right } => {
            fold_hir_expr(left);
            fold_hir_expr(right);
            let folded = fold_binary(*op, left, right, &expr.ty);
            if let Some(folded) = folded {
                expr.kind = folded;
            }
        }
        _ => {}
    }
}

fn fold_binary(
    op: BinaryOp,
    left: &HirExpr,
    right: &HirExpr,
    result: &Type,
) -> Option<HirExprKind> {
    use BinaryOp::*;
    match (&left.kind, &right.kind) {
        (HirExprKind::Int(a), HirExprKind::Int(b)) => match op {
            Add | Sub | Mul | Div | Mod => {
                let value = match (op, result) {
                    (Add, Type::I32) => Some((*a as i32).wrapping_add(*b as i32) as i64),
                    (Sub, Type::I32) => Some((*a as i32).wrapping_sub(*b as i32) as i64),
                    (Mul, Type::I32) => Some((*a as i32).wrapping_mul(*b as i32) as i64),
                    (Div, Type::I32) => (*a as i32).checked_div(*b as i32).map(i64::from),
                    (Mod, Type::I32) => (*a as i32).checked_rem(*b as i32).map(i64::from),
                    (Add, Type::I64) => Some(a.wrapping_add(*b)),
                    (Sub, Type::I64) => Some(a.wrapping_sub(*b)),
                    (Mul, Type::I64) => Some(a.wrapping_mul(*b)),
                    (Div, Type::I64) => a.checked_div(*b),
                    (Mod, Type::I64) => a.checked_rem(*b),
                    _ => None,
                }?;
                Some(HirExprKind::Int(value))
            }
            Eq => Some(HirExprKind::Bool(a == b)),
            Ne => Some(HirExprKind::Bool(a != b)),
            Lt => Some(HirExprKind::Bool(a < b)),
            Le => Some(HirExprKind::Bool(a <= b)),
            Gt => Some(HirExprKind::Bool(a > b)),
            Ge => Some(HirExprKind::Bool(a >= b)),
            And | Or => None,
        },
        (HirExprKind::Bool(a), HirExprKind::Bool(b)) => match op {
            Eq => Some(HirExprKind::Bool(a == b)),
            Ne => Some(HirExprKind::Bool(a != b)),
            And => Some(HirExprKind::Bool(*a && *b)),
            Or => Some(HirExprKind::Bool(*a || *b)),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) const CHAR_PRINTER: &str = r#"
define void @vie_print_char(i32 %cp, ptr %stream) {
entry:
  %a = icmp ult i32 %cp, 128
  br i1 %a, label %ascii, label %check_two
ascii:
  %a0 = call i32 @fputc(i32 %cp, ptr %stream)
  br label %newline
check_two:
  %b = icmp ult i32 %cp, 2048
  br i1 %b, label %two, label %check_three
two:
  %t0s = lshr i32 %cp, 6
  %t0 = or i32 %t0s, 192
  %t1s = and i32 %cp, 63
  %t1 = or i32 %t1s, 128
  %t2a = call i32 @fputc(i32 %t0, ptr %stream)
  %t2b = call i32 @fputc(i32 %t1, ptr %stream)
  br label %newline
check_three:
  %c = icmp ult i32 %cp, 65536
  br i1 %c, label %three, label %four
three:
  %u0s = lshr i32 %cp, 12
  %u0 = or i32 %u0s, 224
  %u1s0 = lshr i32 %cp, 6
  %u1s = and i32 %u1s0, 63
  %u1 = or i32 %u1s, 128
  %u2s = and i32 %cp, 63
  %u2 = or i32 %u2s, 128
  %u3a = call i32 @fputc(i32 %u0, ptr %stream)
  %u3b = call i32 @fputc(i32 %u1, ptr %stream)
  %u3c = call i32 @fputc(i32 %u2, ptr %stream)
  br label %newline
four:
  %v0s = lshr i32 %cp, 18
  %v0 = or i32 %v0s, 240
  %v1s0 = lshr i32 %cp, 12
  %v1s = and i32 %v1s0, 63
  %v1 = or i32 %v1s, 128
  %v2s0 = lshr i32 %cp, 6
  %v2s = and i32 %v2s0, 63
  %v2 = or i32 %v2s, 128
  %v3s = and i32 %cp, 63
  %v3 = or i32 %v3s, 128
  %v4a = call i32 @fputc(i32 %v0, ptr %stream)
  %v4b = call i32 @fputc(i32 %v1, ptr %stream)
  %v4c = call i32 @fputc(i32 %v2, ptr %stream)
  %v4d = call i32 @fputc(i32 %v3, ptr %stream)
  br label %newline
newline:
  %nl = call i32 @fputc(i32 10, ptr %stream)
  ret void
}
"#;

pub(crate) fn builtin_signature(name: &str) -> Option<Signature> {
    let sig = |params: Vec<Type>, result: Type| Some(Signature { params, result });
    match name {
        "vfin" => sig(vec![Type::Text], Type::Text),
        "vfout" | "vferr" => sig(vec![Type::Text, Type::Text], Type::Bool),
        "vin" => sig(vec![], Type::Text),
        "teks_panjang" => sig(vec![Type::Text], Type::I32),
        "teks_byte" => sig(vec![Type::Text, Type::I32], Type::I32),
        "teks_sama" => sig(vec![Type::Text, Type::Text], Type::Bool),
        "teks_gabung" => sig(vec![Type::Text, Type::Text], Type::Text),
        "teks_potong" => sig(vec![Type::Text, Type::I32, Type::I32], Type::Text),
        "i32_ke_teks" => sig(vec![Type::I32], Type::Text),
        "teks_ke_i32" => sig(vec![Type::Text], Type::I32),
        "byte_ke_teks" => sig(vec![Type::I32], Type::Text),
        "vexit" => sig(vec![Type::I32], Type::Void),
        "vexec" => sig(vec![Type::Text], Type::I32),
        "varg_jumlah" => sig(vec![], Type::I32),
        "varg" => sig(vec![Type::I32], Type::Text),
        "daftar_i32_buat" => sig(vec![], Type::I32),
        "daftar_i32_tambah" => sig(vec![Type::I32, Type::I32], Type::Void),
        "daftar_i32_ambil" => sig(vec![Type::I32, Type::I32], Type::I32),
        "daftar_i32_ubah" => sig(vec![Type::I32, Type::I32, Type::I32], Type::Void),
        "daftar_i32_panjang" => sig(vec![Type::I32], Type::I32),
        "daftar_teks_buat" => sig(vec![], Type::I32),
        "daftar_teks_tambah" => sig(vec![Type::I32, Type::Text], Type::Void),
        "daftar_teks_ambil" => sig(vec![Type::I32, Type::I32], Type::Text),
        "daftar_teks_ubah" => sig(vec![Type::I32, Type::I32, Type::Text], Type::Void),
        "daftar_teks_panjang" => sig(vec![Type::I32], Type::I32),
        "daftar_teks_gabung" => sig(vec![Type::I32], Type::Text),
        _ => None,
    }
}

pub(crate) fn hir_uses_runtime_builtins(m: &hir::HirModule) -> (bool, bool) {
    fn walk_expr(e: &hir::HirExpr, b: &mut bool, a: &mut bool) {
        match &e.kind {
            hir::HirExprKind::Call { name, args } => {
                if builtin_signature(name).is_some() {
                    *b = true;
                }
                if matches!(name.as_str(), "varg" | "varg_jumlah") {
                    *a = true;
                }
                for arg in args {
                    walk_expr(arg, b, a);
                }
            }
            hir::HirExprKind::Unary { value, .. }
            | hir::HirExprKind::Deref(value)
            | hir::HirExprKind::Move(value)
            | hir::HirExprKind::Field { value, .. }
            | hir::HirExprKind::Borrow { value, .. } => walk_expr(value, b, a),
            hir::HirExprKind::Binary { left, right, .. } => {
                walk_expr(left, b, a);
                walk_expr(right, b, a);
            }
            hir::HirExprKind::Construct { fields, .. } => {
                for (_, f) in fields {
                    walk_expr(f, b, a);
                }
            }
            _ => {}
        }
    }
    fn walk_block(block: &hir::HirBlock, b: &mut bool, a: &mut bool) {
        for s in &block.statements {
            match &s.kind {
                hir::HirStmtKind::Let { value, .. }
                | hir::HirStmtKind::Assign { value, .. }
                | hir::HirStmtKind::AssignField { value, .. }
                | hir::HirStmtKind::Print(value)
                | hir::HirStmtKind::PrintErr(value)
                | hir::HirStmtKind::Expr(value) => walk_expr(value, b, a),
                hir::HirStmtKind::Return(Some(value)) => walk_expr(value, b, a),
                hir::HirStmtKind::If { cond, yes, no } => {
                    walk_expr(cond, b, a);
                    walk_block(yes, b, a);
                    walk_block(no, b, a);
                }
                hir::HirStmtKind::Loop { cond, body } => {
                    walk_expr(cond, b, a);
                    walk_block(body, b, a);
                }
                hir::HirStmtKind::LibraryCall { args, .. } => {
                    for arg in args {
                        walk_expr(arg, b, a);
                    }
                }
                _ => {}
            }
        }
    }
    let (mut builtins, mut argv) = (false, false);
    for f in &m.functions {
        walk_block(&f.body, &mut builtins, &mut argv);
    }
    (builtins, argv)
}

pub(crate) const RUNTIME_PREAMBLE: &str = r#"
@.mode_rb = private unnamed_addr constant [3 x i8] c"rb\00"
@.mode_wb = private unnamed_addr constant [3 x i8] c"wb\00"
@.mode_ab = private unnamed_addr constant [3 x i8] c"ab\00"
@.empty_str = private unnamed_addr constant [1 x i8] c"\00"
@.fmt_d = private unnamed_addr constant [3 x i8] c"%d\00"
@vie_argc = internal global i32 0
@vie_argv = internal global ptr null
declare ptr @fopen(ptr, ptr)
declare i32 @fclose(ptr)
declare i64 @fread(ptr, i64, i64, ptr)
declare i64 @fwrite(ptr, i64, i64, ptr)
declare i32 @fseek(ptr, i64, i32)
declare i64 @ftell(ptr)
declare i64 @read(i32, ptr, i64)
declare ptr @malloc(i64)
declare ptr @realloc(ptr, i64)
declare ptr @memcpy(ptr, ptr, i64)
declare i64 @strlen(ptr)
declare i32 @strcmp(ptr, ptr)
declare i32 @snprintf(ptr, i64, ptr, ...)
declare i32 @atoi(ptr)
declare i32 @system(ptr)
declare void @exit(i32)

define internal i32 @vie_teks_panjang(ptr %s) {
  %len = call i64 @strlen(ptr %s)
  %res = trunc i64 %len to i32
  ret i32 %res
}

define internal i32 @vie_teks_byte(ptr %s, i32 %idx) {
  %neg = icmp slt i32 %idx, 0
  br i1 %neg, label %oob, label %chk
chk:
  %len = call i64 @strlen(ptr %s)
  %idx64 = sext i32 %idx to i64
  %ge = icmp uge i64 %idx64, %len
  br i1 %ge, label %oob, label %ok
ok:
  %p = getelementptr inbounds i8, ptr %s, i64 %idx64
  %b = load i8, ptr %p
  %res = zext i8 %b to i32
  ret i32 %res
oob:
  ret i32 -1
}

define internal i1 @vie_teks_sama(ptr %a, ptr %b) {
  %c = call i32 @strcmp(ptr %a, ptr %b)
  %eq = icmp eq i32 %c, 0
  ret i1 %eq
}

define internal ptr @vie_teks_gabung(ptr %a, ptr %b) {
  %la = call i64 @strlen(ptr %a)
  %lb = call i64 @strlen(ptr %b)
  %tot = add i64 %la, %lb
  %sz = add i64 %tot, 1
  %buf = call ptr @malloc(i64 %sz)
  call ptr @memcpy(ptr %buf, ptr %a, i64 %la)
  %dst2 = getelementptr inbounds i8, ptr %buf, i64 %la
  call ptr @memcpy(ptr %dst2, ptr %b, i64 %lb)
  %end = getelementptr inbounds i8, ptr %buf, i64 %tot
  store i8 0, ptr %end
  ret ptr %buf
}

define internal ptr @vie_teks_potong(ptr %s, i32 %start, i32 %len) {
  %slen = call i64 @strlen(ptr %s)
  %s0 = icmp slt i32 %start, 0
  %st32 = select i1 %s0, i32 0, i32 %start
  %st64 = sext i32 %st32 to i64
  %past = icmp uge i64 %st64, %slen
  br i1 %past, label %empty, label %calc
empty:
  ret ptr @.empty_str
calc:
  %rem = sub i64 %slen, %st64
  %l0 = icmp slt i32 %len, 0
  %l32 = select i1 %l0, i32 0, i32 %len
  %l64 = sext i32 %l32 to i64
  %over = icmp ugt i64 %l64, %rem
  %take = select i1 %over, i64 %rem, i64 %l64
  %sz = add i64 %take, 1
  %buf = call ptr @malloc(i64 %sz)
  %src = getelementptr inbounds i8, ptr %s, i64 %st64
  call ptr @memcpy(ptr %buf, ptr %src, i64 %take)
  %end = getelementptr inbounds i8, ptr %buf, i64 %take
  store i8 0, ptr %end
  ret ptr %buf
}

define internal ptr @vie_i32_ke_teks(i32 %n) {
  %buf = call ptr @malloc(i64 16)
  call i32 (ptr, i64, ptr, ...) @snprintf(ptr %buf, i64 16, ptr @.fmt_d, i32 %n)
  ret ptr %buf
}

define internal i32 @vie_teks_ke_i32(ptr %s) {
  %n = call i32 @atoi(ptr %s)
  ret i32 %n
}

define internal ptr @vie_byte_ke_teks(i32 %b) {
  %buf = call ptr @malloc(i64 2)
  %c = trunc i32 %b to i8
  store i8 %c, ptr %buf
  %p1 = getelementptr inbounds i8, ptr %buf, i64 1
  store i8 0, ptr %p1
  ret ptr %buf
}

define internal ptr @vie_vfin(ptr %path) {
  %f = call ptr @fopen(ptr %path, ptr @.mode_rb)
  %null = icmp eq ptr %f, null
  br i1 %null, label %fail, label %seek
seek:
  call i32 @fseek(ptr %f, i64 0, i32 2)
  %sz = call i64 @ftell(ptr %f)
  call i32 @fseek(ptr %f, i64 0, i32 0)
  %neg = icmp slt i64 %sz, 0
  br i1 %neg, label %close_fail, label %read_body
read_body:
  %alloc = add i64 %sz, 1
  %buf = call ptr @malloc(i64 %alloc)
  %got = call i64 @fread(ptr %buf, i64 1, i64 %sz, ptr %f)
  %end = getelementptr inbounds i8, ptr %buf, i64 %got
  store i8 0, ptr %end
  call i32 @fclose(ptr %f)
  ret ptr %buf
close_fail:
  call i32 @fclose(ptr %f)
  br label %fail
fail:
  ret ptr @.empty_str
}

define internal i1 @vie_file_write_mode(ptr %path, ptr %data, ptr %mode) {
  %f = call ptr @fopen(ptr %path, ptr %mode)
  %null = icmp eq ptr %f, null
  br i1 %null, label %fail, label %write_body
write_body:
  %len = call i64 @strlen(ptr %data)
  call i64 @fwrite(ptr %data, i64 1, i64 %len, ptr %f)
  call i32 @fclose(ptr %f)
  ret i1 1
fail:
  ret i1 0
}

define internal i1 @vie_vfout(ptr %path, ptr %data) {
  %ok = call i1 @vie_file_write_mode(ptr %path, ptr %data, ptr @.mode_wb)
  ret i1 %ok
}

define internal i1 @vie_vferr(ptr %path, ptr %data) {
  %ok = call i1 @vie_file_write_mode(ptr %path, ptr %data, ptr @.mode_ab)
  ret i1 %ok
}

define internal ptr @vie_vin() {
  %buf = call ptr @malloc(i64 4096)
  %i_slot = alloca i64
  store i64 0, ptr %i_slot
  br label %loop
loop:
  %i = load i64, ptr %i_slot
  %full = icmp uge i64 %i, 4095
  br i1 %full, label %done, label %read_ch
read_ch:
  %dst = getelementptr inbounds i8, ptr %buf, i64 %i
  %n = call i64 @read(i32 0, ptr %dst, i64 1)
  %eof = icmp sle i64 %n, 0
  br i1 %eof, label %done, label %check_nl
check_nl:
  %ch = load i8, ptr %dst
  %is_nl = icmp eq i8 %ch, 10
  br i1 %is_nl, label %strip_cr, label %next
next:
  %ni = add i64 %i, 1
  store i64 %ni, ptr %i_slot
  br label %loop
strip_cr:
  %has_prev = icmp ugt i64 %i, 0
  br i1 %has_prev, label %chk_cr, label %done
chk_cr:
  %prev_idx = sub i64 %i, 1
  %prev_p = getelementptr inbounds i8, ptr %buf, i64 %prev_idx
  %prev_ch = load i8, ptr %prev_p
  %is_cr = icmp eq i8 %prev_ch, 13
  br i1 %is_cr, label %dec_cr, label %done
dec_cr:
  store i64 %prev_idx, ptr %i_slot
  br label %done
done:
  %final_i = load i64, ptr %i_slot
  %end = getelementptr inbounds i8, ptr %buf, i64 %final_i
  store i8 0, ptr %end
  ret ptr %buf
}

define internal void @vie_vexit(i32 %code) {
  call void @exit(i32 %code)
  unreachable
}

define internal i32 @vie_vexec(ptr %cmd) {
  %rc = call i32 @system(ptr %cmd)
  ret i32 %rc
}

define internal i32 @vie_varg_jumlah() {
  %c = load i32, ptr @vie_argc
  ret i32 %c
}

define internal ptr @vie_varg(i32 %idx) {
  %neg = icmp slt i32 %idx, 0
  br i1 %neg, label %empty, label %chk
chk:
  %c = load i32, ptr @vie_argc
  %ge = icmp sge i32 %idx, %c
  br i1 %ge, label %empty, label %ok
ok:
  %argv = load ptr, ptr @vie_argv
  %idx64 = sext i32 %idx to i64
  %slot = getelementptr inbounds ptr, ptr %argv, i64 %idx64
  %s = load ptr, ptr %slot
  ret ptr %s
empty:
  ret ptr @.empty_str
}

%vie.list = type { i32, i32, ptr }
@vie_lists_i32 = internal global ptr null
@vie_lists_i32_len = internal global i32 0
@vie_lists_i32_cap = internal global i32 0
@vie_lists_teks = internal global ptr null
@vie_lists_teks_len = internal global i32 0
@vie_lists_teks_cap = internal global i32 0

define internal i32 @vie_daftar_i32_buat() {
  %hdr = call ptr @malloc(i64 24)
  %data = call ptr @malloc(i64 64)
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %p_cap = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 1
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  store i32 0, ptr %p_len
  store i32 16, ptr %p_cap
  store ptr %data, ptr %p_data
  %tlen = load i32, ptr @vie_lists_i32_len
  %tcap = load i32, ptr @vie_lists_i32_cap
  %full = icmp eq i32 %tlen, %tcap
  br i1 %full, label %grow, label %insert
grow:
  %is_z = icmp eq i32 %tcap, 0
  %tcap2 = mul i32 %tcap, 2
  %ncap = select i1 %is_z, i32 16, i32 %tcap2
  %ncap64 = sext i32 %ncap to i64
  %bytes = mul i64 %ncap64, 8
  %old_tbl = load ptr, ptr @vie_lists_i32
  %new_tbl = call ptr @realloc(ptr %old_tbl, i64 %bytes)
  store ptr %new_tbl, ptr @vie_lists_i32
  store i32 %ncap, ptr @vie_lists_i32_cap
  br label %insert
insert:
  %tbl = load ptr, ptr @vie_lists_i32
  %idx64 = sext i32 %tlen to i64
  %slot = getelementptr inbounds ptr, ptr %tbl, i64 %idx64
  store ptr %hdr, ptr %slot
  %nlen = add i32 %tlen, 1
  store i32 %nlen, ptr @vie_lists_i32_len
  ret i32 %tlen
}

define internal ptr @vie_daftar_i32_hdr(i32 %id) {
  %neg = icmp slt i32 %id, 0
  br i1 %neg, label %bad, label %chk
chk:
  %tlen = load i32, ptr @vie_lists_i32_len
  %ge = icmp sge i32 %id, %tlen
  br i1 %ge, label %bad, label %ok
ok:
  %tbl = load ptr, ptr @vie_lists_i32
  %idx64 = sext i32 %id to i64
  %slot = getelementptr inbounds ptr, ptr %tbl, i64 %idx64
  %hdr = load ptr, ptr %slot
  ret ptr %hdr
bad:
  ret ptr null
}

define internal void @vie_daftar_i32_tambah(i32 %id, i32 %val) {
  %hdr = call ptr @vie_daftar_i32_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %done, label %body
body:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %p_cap = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 1
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %len = load i32, ptr %p_len
  %cap = load i32, ptr %p_cap
  %full = icmp eq i32 %len, %cap
  br i1 %full, label %grow, label %push
grow:
  %ncap = mul i32 %cap, 2
  %ncap64 = sext i32 %ncap to i64
  %bytes = mul i64 %ncap64, 4
  %old_d = load ptr, ptr %p_data
  %new_d = call ptr @realloc(ptr %old_d, i64 %bytes)
  store ptr %new_d, ptr %p_data
  store i32 %ncap, ptr %p_cap
  br label %push
push:
  %data = load ptr, ptr %p_data
  %idx64 = sext i32 %len to i64
  %slot = getelementptr inbounds i32, ptr %data, i64 %idx64
  store i32 %val, ptr %slot
  %nlen = add i32 %len, 1
  store i32 %nlen, ptr %p_len
  br label %done
done:
  ret void
}

define internal i32 @vie_daftar_i32_ambil(i32 %id, i32 %idx) {
  %hdr = call ptr @vie_daftar_i32_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %oob, label %chk
chk:
  %neg = icmp slt i32 %idx, 0
  br i1 %neg, label %oob, label %chk2
chk2:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %len = load i32, ptr %p_len
  %ge = icmp sge i32 %idx, %len
  br i1 %ge, label %oob, label %ok
ok:
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %data = load ptr, ptr %p_data
  %idx64 = sext i32 %idx to i64
  %slot = getelementptr inbounds i32, ptr %data, i64 %idx64
  %val = load i32, ptr %slot
  ret i32 %val
oob:
  ret i32 0
}

define internal void @vie_daftar_i32_ubah(i32 %id, i32 %idx, i32 %val) {
  %hdr = call ptr @vie_daftar_i32_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %done, label %chk
chk:
  %neg = icmp slt i32 %idx, 0
  br i1 %neg, label %done, label %chk2
chk2:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %len = load i32, ptr %p_len
  %ge = icmp sge i32 %idx, %len
  br i1 %ge, label %done, label %ok
ok:
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %data = load ptr, ptr %p_data
  %idx64 = sext i32 %idx to i64
  %slot = getelementptr inbounds i32, ptr %data, i64 %idx64
  store i32 %val, ptr %slot
  br label %done
done:
  ret void
}

define internal i32 @vie_daftar_i32_panjang(i32 %id) {
  %hdr = call ptr @vie_daftar_i32_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %oob, label %ok
ok:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %len = load i32, ptr %p_len
  ret i32 %len
oob:
  ret i32 0
}

define internal i32 @vie_daftar_teks_buat() {
  %hdr = call ptr @malloc(i64 24)
  %data = call ptr @malloc(i64 128)
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %p_cap = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 1
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  store i32 0, ptr %p_len
  store i32 16, ptr %p_cap
  store ptr %data, ptr %p_data
  %tlen = load i32, ptr @vie_lists_teks_len
  %tcap = load i32, ptr @vie_lists_teks_cap
  %full = icmp eq i32 %tlen, %tcap
  br i1 %full, label %grow, label %insert
grow:
  %is_z = icmp eq i32 %tcap, 0
  %tcap2 = mul i32 %tcap, 2
  %ncap = select i1 %is_z, i32 16, i32 %tcap2
  %ncap64 = sext i32 %ncap to i64
  %bytes = mul i64 %ncap64, 8
  %old_tbl = load ptr, ptr @vie_lists_teks
  %new_tbl = call ptr @realloc(ptr %old_tbl, i64 %bytes)
  store ptr %new_tbl, ptr @vie_lists_teks
  store i32 %ncap, ptr @vie_lists_teks_cap
  br label %insert
insert:
  %tbl = load ptr, ptr @vie_lists_teks
  %idx64 = sext i32 %tlen to i64
  %slot = getelementptr inbounds ptr, ptr %tbl, i64 %idx64
  store ptr %hdr, ptr %slot
  %nlen = add i32 %tlen, 1
  store i32 %nlen, ptr @vie_lists_teks_len
  ret i32 %tlen
}

define internal ptr @vie_daftar_teks_hdr(i32 %id) {
  %neg = icmp slt i32 %id, 0
  br i1 %neg, label %bad, label %chk
chk:
  %tlen = load i32, ptr @vie_lists_teks_len
  %ge = icmp sge i32 %id, %tlen
  br i1 %ge, label %bad, label %ok
ok:
  %tbl = load ptr, ptr @vie_lists_teks
  %idx64 = sext i32 %id to i64
  %slot = getelementptr inbounds ptr, ptr %tbl, i64 %idx64
  %hdr = load ptr, ptr %slot
  ret ptr %hdr
bad:
  ret ptr null
}

define internal void @vie_daftar_teks_tambah(i32 %id, ptr %val) {
  %hdr = call ptr @vie_daftar_teks_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %done, label %body
body:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %p_cap = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 1
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %len = load i32, ptr %p_len
  %cap = load i32, ptr %p_cap
  %full = icmp eq i32 %len, %cap
  br i1 %full, label %grow, label %push
grow:
  %ncap = mul i32 %cap, 2
  %ncap64 = sext i32 %ncap to i64
  %bytes = mul i64 %ncap64, 8
  %old_d = load ptr, ptr %p_data
  %new_d = call ptr @realloc(ptr %old_d, i64 %bytes)
  store ptr %new_d, ptr %p_data
  store i32 %ncap, ptr %p_cap
  br label %push
push:
  %data = load ptr, ptr %p_data
  %idx64 = sext i32 %len to i64
  %slot = getelementptr inbounds ptr, ptr %data, i64 %idx64
  store ptr %val, ptr %slot
  %nlen = add i32 %len, 1
  store i32 %nlen, ptr %p_len
  br label %done
done:
  ret void
}

define internal ptr @vie_daftar_teks_ambil(i32 %id, i32 %idx) {
  %hdr = call ptr @vie_daftar_teks_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %oob, label %chk
chk:
  %neg = icmp slt i32 %idx, 0
  br i1 %neg, label %oob, label %chk2
chk2:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %len = load i32, ptr %p_len
  %ge = icmp sge i32 %idx, %len
  br i1 %ge, label %oob, label %ok
ok:
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %data = load ptr, ptr %p_data
  %idx64 = sext i32 %idx to i64
  %slot = getelementptr inbounds ptr, ptr %data, i64 %idx64
  %val = load ptr, ptr %slot
  ret ptr %val
oob:
  ret ptr @.empty_str
}

define internal void @vie_daftar_teks_ubah(i32 %id, i32 %idx, ptr %val) {
  %hdr = call ptr @vie_daftar_teks_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %done, label %chk
chk:
  %neg = icmp slt i32 %idx, 0
  br i1 %neg, label %done, label %chk2
chk2:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %len = load i32, ptr %p_len
  %ge = icmp sge i32 %idx, %len
  br i1 %ge, label %done, label %ok
ok:
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %data = load ptr, ptr %p_data
  %idx64 = sext i32 %idx to i64
  %slot = getelementptr inbounds ptr, ptr %data, i64 %idx64
  store ptr %val, ptr %slot
  br label %done
done:
  ret void
}

define internal i32 @vie_daftar_teks_panjang(i32 %id) {
  %hdr = call ptr @vie_daftar_teks_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %oob, label %ok
ok:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %len = load i32, ptr %p_len
  ret i32 %len
oob:
  ret i32 0
}

define internal ptr @vie_daftar_teks_gabung(i32 %id) {
  %hdr = call ptr @vie_daftar_teks_hdr(i32 %id)
  %null = icmp eq ptr %hdr, null
  br i1 %null, label %empty, label %init
empty:
  ret ptr @.empty_str
init:
  %p_len = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 0
  %p_data = getelementptr inbounds %vie.list, ptr %hdr, i32 0, i32 2
  %len = load i32, ptr %p_len
  %data = load ptr, ptr %p_data
  %i_slot = alloca i32
  %tot_slot = alloca i64
  store i32 0, ptr %i_slot
  store i64 0, ptr %tot_slot
  br label %sum_loop
sum_loop:
  %i = load i32, ptr %i_slot
  %done_sum = icmp sge i32 %i, %len
  br i1 %done_sum, label %alloc_buf, label %sum_step
sum_step:
  %i64 = sext i32 %i to i64
  %sp = getelementptr inbounds ptr, ptr %data, i64 %i64
  %s = load ptr, ptr %sp
  %sl = call i64 @strlen(ptr %s)
  %cur_tot = load i64, ptr %tot_slot
  %ntot = add i64 %cur_tot, %sl
  store i64 %ntot, ptr %tot_slot
  %ni = add i32 %i, 1
  store i32 %ni, ptr %i_slot
  br label %sum_loop
alloc_buf:
  %tot = load i64, ptr %tot_slot
  %alloc_sz = add i64 %tot, 1
  %buf = call ptr @malloc(i64 %alloc_sz)
  %pos_slot = alloca i64
  store i64 0, ptr %pos_slot
  store i32 0, ptr %i_slot
  br label %copy_loop
copy_loop:
  %ci = load i32, ptr %i_slot
  %done_copy = icmp sge i32 %ci, %len
  br i1 %done_copy, label %finish, label %copy_step
copy_step:
  %ci64 = sext i32 %ci to i64
  %csp = getelementptr inbounds ptr, ptr %data, i64 %ci64
  %cs = load ptr, ptr %csp
  %csl = call i64 @strlen(ptr %cs)
  %pos = load i64, ptr %pos_slot
  %dst = getelementptr inbounds i8, ptr %buf, i64 %pos
  call ptr @memcpy(ptr %dst, ptr %cs, i64 %csl)
  %npos = add i64 %pos, %csl
  store i64 %npos, ptr %pos_slot
  %nci = add i32 %ci, 1
  store i32 %nci, ptr %i_slot
  br label %copy_loop
finish:
  %end = getelementptr inbounds i8, ptr %buf, i64 %tot
  store i8 0, ptr %end
  ret ptr %buf
}
"#;

pub fn llvm_ir_ast(m: &IrModule) -> Result<String, Diagnostic> {
    verify_ir(m)?;
    let mut g = AstGenerator {
        out: String::new(),
        strings: Vec::new(),
        next: 0,
        functions: m
            .functions
            .iter()
            .map(|f| (f.source.name.clone(), f.signature.clone()))
            .collect(),
        structs: m.hir.structs.clone(),
        loops: Vec::new(),
        terminated: false,
        return_type: Type::Void,
    };
    g.out.push_str("@.fmt_i32 = private unnamed_addr constant [4 x i8] c\"%d\\0A\\00\"\n@.fmt_i64 = private unnamed_addr constant [6 x i8] c\"%lld\\0A\\00\"\n@.fmt_f64 = private unnamed_addr constant [7 x i8] c\"%.17g\\0A\\00\"\ndeclare i32 @printf(ptr, ...)\n@stdout = external global ptr\n@stderr = external global ptr\ndeclare i32 @fprintf(ptr, ptr, ...)\ndeclare i32 @fputc(i32, ptr)\ndeclare void @llvm.trap()\n\n");
    let struct_definitions = g
        .structs
        .iter()
        .map(|structure| {
            let fields = structure
                .fields
                .iter()
                .map(|field| llty(&field.ty))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{} = type {{ {fields} }}\n",
                llty(&Type::Struct(structure.name.clone()))
            )
        })
        .collect::<Vec<_>>();
    for definition in struct_definitions {
        g.out.push_str(&definition);
    }
    if !g.structs.is_empty() {
        g.out.push('\n');
    }
    for f in &m.functions {
        g.function(&f.source)?
    }
    let mut all = g.out;
    for (i, s) in g.strings.iter().enumerate() {
        all.push_str(&format!(
            "@.str{i} = private unnamed_addr constant [{} x i8] c\"{}\\00\"\n",
            s.len() + 1,
            llvm_escape(s)
        ))
    }
    all.push_str(CHAR_PRINTER);
    let (uses_builtins, uses_argv) = hir_uses_runtime_builtins(&m.hir);
    if uses_builtins {
        all.push_str(RUNTIME_PREAMBLE);
    }
    if uses_argv {
        all.push_str("\ndefine i32 @main(i32 %argc, ptr %argv) {\nentry:\n  store i32 %argc, ptr @vie_argc\n  store ptr %argv, ptr @vie_argv\n  call void @vie_utama()\n  ret i32 0\n}\n");
    } else {
        all.push_str("\ndefine i32 @main() {\nentry:\n  call void @vie_utama()\n  ret i32 0\n}\n");
    }
    Ok(all)
}
/// Menghasilkan LLVM IR dengan membaca HIR secara langsung.
pub fn llvm_ir(m: &IrModule) -> Result<String, Diagnostic> {
    llvm_hir::generate(m)
}

pub(crate) fn llvm_float(value: f64) -> String {
    let text = format!("{value:?}");
    if let Some(index) = text.find(['e', 'E']) {
        let (mantissa, exponent) = text.split_at(index);
        if !mantissa.contains('.') {
            return format!("{mantissa}.0{exponent}");
        }
    }
    text
}

pub(crate) fn llvm_escape(s: &str) -> String {
    let mut r = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric()
            || b == b' '
            || b == b'.'
            || b == b','
            || b == b'!'
            || b == b'-'
            || b == b'_'
        {
            r.push(b as char)
        } else {
            r.push_str(&format!("\\{:02X}", b))
        }
    }
    r
}
fn ast_expr_span(expression: &Expr) -> vie_syntax::Span {
    match expression {
        Expr::Int(_, span)
        | Expr::Float(_, span)
        | Expr::Text(_, span)
        | Expr::Character(_, span)
        | Expr::Bool(_, span)
        | Expr::Name(_, span)
        | Expr::Call(_, _, span) => *span,
        Expr::Struct { span, .. }
        | Expr::Field { span, .. }
        | Expr::Unary { span, .. }
        | Expr::Move { span, .. }
        | Expr::Borrow { span, .. }
        | Expr::Binary { span, .. } => *span,
    }
}

struct AstGenerator {
    out: String,
    strings: Vec<String>,
    next: u64,
    functions: HashMap<String, Signature>,
    structs: Vec<StructDecl>,
    loops: Vec<(String, String)>,
    terminated: bool,
    return_type: Type,
}
impl AstGenerator {
    fn id(&mut self) -> String {
        let n = self.next;
        self.next += 1;
        format!("%v{n}")
    }
    fn function(&mut self, f: &Function) -> Result<(), Diagnostic> {
        let ret = llty(&f.result);
        self.return_type = f.result.clone();
        let ps = f
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{} %arg{i}", llty(&p.ty)))
            .collect::<Vec<_>>()
            .join(", ");
        self.out
            .push_str(&format!("define {ret} @vie_{}({ps}) {{\nentry:\n", f.name));
        let mut env = HashMap::new();
        for (i, p) in f.params.iter().enumerate() {
            let slot = self.id();
            self.out.push_str(&format!(
                "  {slot} = alloca {}\n  store {} %arg{i}, ptr {slot}\n",
                llty(&p.ty),
                llty(&p.ty)
            ));
            // Parameter mutable menurut lowering dan semantic analysis.
            env.insert(p.name.clone(), (p.ty.clone(), slot, true));
        }
        self.terminated = false;
        for s in &f.body {
            self.stmt(s, &mut env)?
        }
        if !self.terminated {
            if f.result == Type::Void {
                self.out.push_str("  ret void\n")
            } else {
                return Err(diag(
                    "VUE-CG-001",
                    "fungsi non-void harus mengembalikan nilai pada semua jalur",
                    f.span,
                ));
            }
        }
        self.out.push_str("}\n\n");
        Ok(())
    }
    fn stmt(
        &mut self,
        s: &Stmt,
        env: &mut HashMap<String, (Type, String, bool)>,
    ) -> Result<(), Diagnostic> {
        if self.terminated {
            return Ok(());
        }
        match s {
            Stmt::Let {
                name,
                mutable,
                ty,
                value,
                ..
            } => {
                if let Expr::Borrow {
                    mutable: borrow_mutable,
                    value: borrowed,
                    ..
                } = value
                {
                    let (owner_ptr, owner_type) = self.projected_address(borrowed, env)?;
                    let declared = ty.as_ref().unwrap_or(&owner_type);
                    if let Type::Reference { kind, referent, .. } = declared {
                        if **referent != owner_type
                            || (*kind == vie_syntax::ReferenceKind::Exclusive) != *borrow_mutable
                        {
                            return Err(diag(
                                "VUE-CG-021",
                                "tipe reference borrower tidak cocok dengan place",
                                ast_expr_span(borrowed),
                            ));
                        }
                        let slot = self.id();
                        self.out.push_str(&format!(
                            "  {slot} = alloca ptr\n  store ptr {owner_ptr}, ptr {slot}\n"
                        ));
                        env.insert(name.clone(), (declared.clone(), slot, *mutable));
                        return Ok(());
                    }
                    if declared != &owner_type {
                        return Err(diag(
                            "VUE-CG-021",
                            "tipe borrower tidak cocok dengan place yang dipinjam",
                            ast_expr_span(borrowed),
                        ));
                    }
                    env.insert(name.clone(), (owner_type, owner_ptr, *borrow_mutable));
                    return Ok(());
                }
                let (v, actual_ty) = self.expr(value, env)?;
                let t = ty.clone().unwrap_or_else(|| actual_ty.clone());
                let same_reference_shape = crate::reference::parameter_compatible(&t, &actual_ty);
                if t != actual_ty
                    && !same_reference_shape
                    && !(t == Type::I64 && matches!(value, Expr::Int(..)))
                {
                    return Err(diag(
                        "VUE-CG-003",
                        format!("deklarasi AST meminta {t:?}, ekspresi menghasilkan {actual_ty:?}"),
                        Default::default(),
                    ));
                }
                let p = self.id();
                self.out.push_str(&format!(
                    "  {p} = alloca {}\n  store {} {v}, ptr {p}\n",
                    llty(&t),
                    llty(&t)
                ));
                env.insert(name.clone(), (t, p, *mutable));
            }
            Stmt::Assign { name, value, .. } => {
                // Evaluasi RHS sekali; nilai dan tipe berasal dari evaluasi yang sama.
                let (v, t) = self.expr(value, env)?;
                let (a, p, m) = env.get(name).cloned().unwrap();
                let exclusive_reference = matches!(
                    a,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Exclusive,
                        ..
                    }
                );
                if !m && !exclusive_reference {
                    return Err(diag(
                        "VUE-CG-002",
                        "assignment immutable lolos hingga codegen",
                        Default::default(),
                    ));
                }
                if let Type::Reference {
                    kind: vie_syntax::ReferenceKind::Exclusive,
                    referent,
                    ..
                } = &a
                {
                    if **referent != t {
                        return Err(diag(
                            "VUE-CG-003",
                            "assignment melalui reference berbeda tipe",
                            Default::default(),
                        ));
                    }
                    let address = self.id();
                    self.out.push_str(&format!(
                        "  {address} = load ptr, ptr {p}\n  store {} {v}, ptr {address}\n",
                        llty(referent)
                    ));
                    return Ok(());
                }
                if matches!(
                    a,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    }
                ) {
                    return Err(diag(
                        "VUE-REF-011",
                        "write melalui shared reference ditolak codegen AST",
                        Default::default(),
                    ));
                }
                if a != t && !(a == Type::I64 && matches!(value, Expr::Int(..))) {
                    return Err(diag(
                        "VUE-CG-003",
                        "assignment IR berbeda tipe",
                        Default::default(),
                    ));
                }
                self.out
                    .push_str(&format!("  store {} {v}, ptr {p}\n", llty(&a)));
            }
            Stmt::AssignField {
                root,
                fields,
                value,
                span,
            } => {
                let (rhs, rhs_ty) = self.expr(value, env)?;
                let (root_ty, root_ptr, mutable) = env.get(root).cloned().ok_or_else(|| {
                    diag(
                        "VUE-CG-005",
                        format!("binding '{root}' tidak ditemukan"),
                        *span,
                    )
                })?;
                if !mutable {
                    return Err(diag(
                        "VUE-CG-002",
                        format!("field pada binding immutable '{root}' tidak dapat diubah"),
                        *span,
                    ));
                }
                let indexes = self.field_path(&root_ty, fields, *span)?;
                let leaf_ty = self.projected_type(&root_ty, &indexes, *span)?;
                if let Type::Reference {
                    kind: vie_syntax::ReferenceKind::Exclusive,
                    referent,
                    ..
                } = &leaf_ty
                {
                    if **referent != rhs_ty
                        && !(**referent == Type::I64 && matches!(value, Expr::Int(..)))
                    {
                        return Err(diag(
                            "VUE-CG-003",
                            "nilai tidak sesuai referent reference field",
                            *span,
                        ));
                    }
                    let mut pointer = root_ptr.clone();
                    let mut current_ty = root_ty.clone();
                    for index in &indexes {
                        let address = self.id();
                        self.out.push_str(&format!("  {address} = getelementptr inbounds {}, ptr {pointer}, i32 0, i32 {index}\n", llty(&current_ty)));
                        pointer = address;
                        current_ty = self.projected_type(&current_ty, &[*index], *span)?;
                    }
                    let address = self.id();
                    self.out.push_str(&format!(
                        "  {address} = load ptr, ptr {pointer}\n  store {} {rhs}, ptr {address}\n",
                        llty(referent)
                    ));
                    return Ok(());
                }
                if matches!(
                    leaf_ty,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    }
                ) {
                    return Err(diag(
                        "VUE-REF-011",
                        "write melalui shared reference field ditolak codegen AST",
                        *span,
                    ));
                }
                if leaf_ty != rhs_ty && !(leaf_ty == Type::I64 && matches!(value, Expr::Int(..))) {
                    return Err(diag(
                        "VUE-CG-003",
                        format!("field assignment bertipe {rhs_ty:?}, target bertipe {leaf_ty:?}"),
                        *span,
                    ));
                }
                let old = self.id();
                self.out.push_str(&format!(
                    "  {old} = load {}, ptr {root_ptr}\n",
                    llty(&root_ty)
                ));
                let (updated, _) = self.update_aggregate(&root_ty, &old, &indexes, &rhs, *span)?;
                self.out.push_str(&format!(
                    "  store {} {updated}, ptr {root_ptr}\n",
                    llty(&root_ty)
                ));
            }
            Stmt::Return(e, _) => {
                if let Some(e) = e {
                    let (v, t) = self.expr(e, env)?;
                    let out_ty = if self.return_type == Type::I64 && matches!(e, Expr::Int(..)) {
                        Type::I64
                    } else {
                        t
                    };
                    self.out.push_str(&format!("  ret {} {v}\n", llty(&out_ty)))
                } else {
                    self.out.push_str("  ret void\n")
                }
                self.terminated = true
            }
            Stmt::LibraryCall {
                module,
                operation,
                args,
                ..
            } => {
                let (a, _) = self.expr(&args[0], env)?;
                let (b, _) = self.expr(&args[1], env)?;
                let Some(intrinsic) = vie_stdlib::cari(module, operation) else {
                    return Err(diag(
                        "VUE-CG-010",
                        "intrinsik tidak terdaftar",
                        Default::default(),
                    ));
                };
                let op = intrinsic.nama_ir();
                let value = self.id();
                self.out.push_str(&format!("  {value} = {op} i32 {a}, {b}\n  call i32 (ptr, ...) @printf(ptr getelementptr inbounds ([4 x i8], ptr @.fmt_i32, i64 0, i64 0), i32 {value})\n"));
            }
            Stmt::Print(e, _) | Stmt::PrintErr(e, _) => {
                let is_err = matches!(s, Stmt::PrintErr(..));
                let (v, t) = self.expr(e, env)?;
                let (name, stream) = if is_err {
                    let p = self.id();
                    self.out
                        .push_str(&format!("  {p} = load ptr, ptr @stderr\n"));
                    ("fprintf", format!("ptr {p}, "))
                } else {
                    ("printf", String::new())
                };
                if t == Type::Char {
                    let stream_ptr = if is_err {
                        stream.trim_end_matches(", ").to_owned()
                    } else {
                        let ptr = self.id();
                        self.out
                            .push_str(&format!("  {ptr} = load ptr, ptr @stdout\n"));
                        format!("ptr {ptr}")
                    };
                    self.out.push_str(&format!(
                        "  call void @vie_print_char(i32 {v}, {stream_ptr})\n"
                    ));
                } else {
                    match t {
                    Type::Text=>{let fmt=self.strptr("%s\n");self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr {fmt}, ptr {v})\n"))},
                    Type::I64=>self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([6 x i8], ptr @.fmt_i64, i64 0, i64 0), i64 {v})\n")),
                    Type::F64=>self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([7 x i8], ptr @.fmt_f64, i64 0, i64 0), double {v})\n")),
                    Type::Bool=>{let widened=self.id();self.out.push_str(&format!("  {widened} = zext i1 {v} to i32\n  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([4 x i8], ptr @.fmt_i32, i64 0, i64 0), i32 {widened})\n"))},
                    _=>self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([4 x i8], ptr @.fmt_i32, i64 0, i64 0), i32 {v})\n")),
                }
                }
            }
            Stmt::Expr(e, _) => {
                self.expr(e, env)?;
            }
            Stmt::If { cond, yes, no, .. } => {
                let (c, _) = self.expr(cond, env)?;
                let y = self.id().trim_start_matches('%').to_string();
                let n = self.id().trim_start_matches('%').to_string();
                let end = self.id().trim_start_matches('%').to_string();
                self.out
                    .push_str(&format!("  br i1 {c}, label %{y}, label %{n}\n{y}:\n"));
                let mut ey = env.clone();
                self.terminated = false;
                for x in yes {
                    self.stmt(x, &mut ey)?
                }
                let yt = self.terminated;
                if !yt {
                    self.out.push_str(&format!("  br label %{end}\n"))
                }
                self.out.push_str(&format!("{n}:\n"));
                let mut en = env.clone();
                self.terminated = false;
                for x in no {
                    self.stmt(x, &mut en)?
                }
                let nt = self.terminated;
                if !nt {
                    self.out.push_str(&format!("  br label %{end}\n"))
                }
                if yt && nt {
                    self.terminated = true
                } else {
                    self.out.push_str(&format!("{end}:\n"));
                    self.terminated = false
                }
            }
            Stmt::While { cond, body, .. } => {
                let cblock = self.id().trim_start_matches('%').to_string();
                let bblock = self.id().trim_start_matches('%').to_string();
                let end = self.id().trim_start_matches('%').to_string();
                self.out
                    .push_str(&format!("  br label %{cblock}\n{cblock}:\n"));
                let (c, _) = self.expr(cond, env)?;
                self.out.push_str(&format!(
                    "  br i1 {c}, label %{bblock}, label %{end}\n{bblock}:\n"
                ));
                self.loops.push((end.clone(), cblock.clone()));
                let mut e = env.clone();
                self.terminated = false;
                for x in body {
                    self.stmt(x, &mut e)?
                }
                if !self.terminated {
                    self.out.push_str(&format!("  br label %{cblock}\n"))
                }
                self.loops.pop();
                self.out.push_str(&format!("{end}:\n"));
                self.terminated = false
            }
            Stmt::Break(_) => {
                let Some((end, _)) = self.loops.last() else {
                    return Err(diag(
                        "VUE-CG-004",
                        "hentikan di luar loop backend",
                        Default::default(),
                    ));
                };
                self.out.push_str(&format!("  br label %{end}\n"));
                self.terminated = true
            }
            Stmt::EndBorrow { .. } => {}
            Stmt::Continue(_) => {
                let Some((_, cond)) = self.loops.last() else {
                    return Err(diag(
                        "VUE-CG-005",
                        "lanjutkan di luar loop backend",
                        Default::default(),
                    ));
                };
                self.out.push_str(&format!("  br label %{cond}\n"));
                self.terminated = true
            }
        }
        Ok(())
    }
    fn projected_address(
        &mut self,
        expression: &Expr,
        env: &HashMap<String, (Type, String, bool)>,
    ) -> Result<(String, Type), Diagnostic> {
        let mut names = Vec::new();
        let mut cursor = expression;
        while let Expr::Field { value, name, .. } = cursor {
            names.push(name.clone());
            cursor = value;
        }
        let Expr::Name(root, span) = cursor else {
            return Err(diag(
                "VUE-CG-021",
                "borrow AST hanya mendukung binding dan projection field",
                ast_expr_span(expression),
            ));
        };
        let Some((mut ty, mut ptr, _)) = env.get(root).cloned() else {
            return Err(diag(
                "VUE-CG-022",
                "owner borrow tidak ditemukan backend",
                *span,
            ));
        };
        if names.is_empty() {
            return Ok((ptr, ty));
        }
        names.reverse();
        let indexes = self.field_path(&ty, &names, *span)?;
        for index in indexes {
            let Type::Struct(struct_name) = &ty else {
                return Err(diag("VUE-CG-035", "field parent bukan Struct", *span));
            };
            let field_ty = self
                .structs
                .iter()
                .find(|decl| decl.name == *struct_name)
                .and_then(|decl| decl.fields.get(index as usize))
                .map(|field| field.ty.clone())
                .ok_or_else(|| diag("VUE-CG-032", "indeks field tidak valid", *span))?;
            let address = self.id();
            self.out.push_str(&format!(
                "  {address} = getelementptr inbounds {}, ptr {ptr}, i32 0, i32 {index}\n",
                llty(&ty)
            ));
            ptr = address;
            ty = field_ty;
        }
        Ok((ptr, ty))
    }

    fn field_path(
        &self,
        base: &Type,
        names: &[String],
        span: vie_syntax::Span,
    ) -> Result<Vec<u32>, Diagnostic> {
        if names.is_empty() {
            return Err(diag(
                "VUE-CG-036",
                "field assignment harus memiliki setidaknya satu proyeksi",
                span,
            ));
        }
        let mut ty = base.clone();
        let mut indexes = Vec::with_capacity(names.len());
        for name in names {
            let Type::Struct(struct_name) = &ty else {
                return Err(diag(
                    "VUE-CG-035",
                    format!("field '{name}' diproyeksikan dari tipe non-struktur {ty:?}"),
                    span,
                ));
            };
            let decl = self
                .structs
                .iter()
                .find(|item| item.name == *struct_name)
                .ok_or_else(|| {
                    diag(
                        "VUE-CG-030",
                        format!("struktur '{struct_name}' tidak ditemukan pada backend AST"),
                        span,
                    )
                })?;
            let (index, field) = decl
                .fields
                .iter()
                .enumerate()
                .find(|(_, field)| field.name == *name)
                .ok_or_else(|| {
                    diag(
                        "VUE-CG-032",
                        format!("field '{name}' tidak dikenal pada '{struct_name}'"),
                        span,
                    )
                })?;
            indexes.push(index as u32);
            ty = field.ty.clone();
        }
        Ok(indexes)
    }
    fn projected_type(
        &self,
        base: &Type,
        indexes: &[u32],
        span: vie_syntax::Span,
    ) -> Result<Type, Diagnostic> {
        let mut ty = base.clone();
        for index in indexes {
            let Type::Struct(struct_name) = &ty else {
                return Err(diag(
                    "VUE-CG-035",
                    "proyeksi LLVM field melewati tipe non-struktur",
                    span,
                ));
            };
            let field = self
                .structs
                .iter()
                .find(|item| item.name == *struct_name)
                .and_then(|item| item.fields.get(*index as usize))
                .ok_or_else(|| {
                    diag(
                        "VUE-CG-037",
                        format!("indeks field {index} tidak ada pada '{struct_name}'"),
                        span,
                    )
                })?;
            ty = field.ty.clone();
        }
        Ok(ty)
    }
    fn update_aggregate(
        &mut self,
        ty: &Type,
        old: &str,
        path: &[u32],
        rhs: &str,
        span: vie_syntax::Span,
    ) -> Result<(String, Type), Diagnostic> {
        let Some((&index, rest)) = path.split_first() else {
            return Err(diag("VUE-CG-036", "field assignment tanpa proyeksi", span));
        };
        let field_ty = self.projected_type(ty, &[index], span)?;
        if rest.is_empty() {
            let value = self.id();
            self.out.push_str(&format!(
                "  {value} = insertvalue {} {old}, {} {rhs}, {index}\n",
                llty(ty),
                llty(&field_ty)
            ));
            return Ok((value, field_ty));
        }
        let child = self.id();
        self.out.push_str(&format!(
            "  {child} = extractvalue {} {old}, {index}\n",
            llty(ty)
        ));
        let (updated_child, leaf_ty) = self.update_aggregate(&field_ty, &child, rest, rhs, span)?;
        let updated = self.id();
        self.out.push_str(&format!(
            "  {updated} = insertvalue {} {old}, {} {updated_child}, {index}\n",
            llty(ty),
            llty(&field_ty)
        ));
        Ok((updated, leaf_ty))
    }
    fn strptr(&mut self, s: &str) -> String {
        let idx = self.strings.len();
        self.strings.push(s.into());
        format!(
            "getelementptr inbounds ([{} x i8], ptr @.str{idx}, i64 0, i64 0)",
            s.len() + 1
        )
    }
    fn expr(
        &mut self,
        e: &Expr,
        env: &HashMap<String, (Type, String, bool)>,
    ) -> Result<(String, Type), Diagnostic> {
        Ok(match e {
            Expr::Int(n, _) => (
                n.to_string(),
                if i32::try_from(*n).is_ok() {
                    Type::I32
                } else {
                    Type::I64
                },
            ),
            Expr::Float(value, _) => (llvm_float(*value), Type::F64),
            Expr::Character(value, _) => ((*value as u32).to_string(), Type::Char),
            Expr::Bool(b, _) => ((if *b { "1" } else { "0" }).into(), Type::Bool),
            Expr::Text(s, _) => {
                let idx = self.strings.len();
                self.strings.push(s.clone());
                (
                    format!(
                        "getelementptr inbounds ([{} x i8], ptr @.str{idx}, i64 0, i64 0)",
                        s.len() + 1
                    ),
                    Type::Text,
                )
            }
            Expr::Name(n, sp) => {
                let Some((t, p, _)) = env.get(n) else {
                    return Err(diag("VUE-CG-005", "nama tidak dikenal backend", *sp));
                };
                let v = self.id();
                self.out
                    .push_str(&format!("  {v} = load {}, ptr {p}\n", llty(t)));
                (v, t.clone())
            }
            Expr::Struct { name, fields, span } => {
                let ty = Type::Struct(name.clone());
                let mut aggregate = "zeroinitializer".to_owned();
                let mut seen = HashSet::new();
                let declared_fields = self
                    .structs
                    .iter()
                    .find(|item| item.name == *name)
                    .map(|item| item.fields.clone())
                    .ok_or_else(|| {
                        diag(
                            "VUE-CG-030",
                            format!("struktur '{name}' tidak ditemukan pada backend AST"),
                            *span,
                        )
                    })?;
                for (field_name, field_expr) in fields {
                    if !seen.insert(field_name.as_str()) {
                        return Err(diag(
                            "VUE-CG-031",
                            format!("initializer field '{field_name}' berulang"),
                            *span,
                        ));
                    }
                    let (index, field_ty) = declared_fields
                        .iter()
                        .enumerate()
                        .find(|(_, field)| field.name == *field_name)
                        .map(|(index, field)| (index, field.ty.clone()))
                        .ok_or_else(|| {
                            diag(
                                "VUE-CG-032",
                                format!("field '{field_name}' tidak dikenal pada '{name}'"),
                                *span,
                            )
                        })?;
                    let (value, actual_ty) = if let (
                        Type::Reference { kind, referent, .. },
                        Expr::Borrow {
                            mutable,
                            value: owner,
                            ..
                        },
                    ) = (&field_ty, field_expr)
                    {
                        if (*kind == vie_syntax::ReferenceKind::Exclusive) != *mutable {
                            return Err(diag(
                                "VUE-REF-007",
                                "kind reference field tidak cocok dengan borrow",
                                *span,
                            ));
                        }
                        let (address, owner_ty) = self.projected_address(owner, env)?;
                        if owner_ty != **referent {
                            return Err(diag(
                                "VUE-REF-007",
                                "tipe owner tidak cocok dengan referent reference field",
                                *span,
                            ));
                        }
                        (address, field_ty.clone())
                    } else {
                        self.expr(field_expr, env)?
                    };
                    let reference_match =
                        crate::reference::parameter_compatible(&actual_ty, &field_ty);
                    if actual_ty != field_ty
                        && !reference_match
                        && !(field_ty == Type::I64 && matches!(field_expr, Expr::Int(..)))
                    {
                        return Err(diag(
                            "VUE-CG-033",
                            format!(
                                "initializer '{field_name}' bertipe {actual_ty:?}, field meminta {field_ty:?}"
                            ),
                            *span,
                        ));
                    }
                    let next = self.id();
                    self.out.push_str(&format!(
                        "  {next} = insertvalue {} {aggregate}, {} {value}, {index}\n",
                        llty(&ty),
                        llty(&field_ty)
                    ));
                    aggregate = next;
                }
                if seen.len() != declared_fields.len() {
                    return Err(diag(
                        "VUE-CG-034",
                        format!("initializer struktur '{name}' tidak mengisi seluruh field"),
                        *span,
                    ));
                }
                (aggregate, ty)
            }
            Expr::Field { value, name, span } => {
                let (aggregate, base_ty) = self.expr(value, env)?;
                let Type::Struct(struct_name) = &base_ty else {
                    return Err(diag(
                        "VUE-CG-035",
                        format!("field '{name}' diakses pada tipe non-struktur {base_ty:?}"),
                        *span,
                    ));
                };
                let decl = self
                    .structs
                    .iter()
                    .find(|item| item.name == *struct_name)
                    .ok_or_else(|| {
                        diag(
                            "VUE-CG-030",
                            format!("struktur '{struct_name}' tidak ditemukan pada backend AST"),
                            *span,
                        )
                    })?;
                let (index, field_ty) = decl
                    .fields
                    .iter()
                    .enumerate()
                    .find(|(_, field)| field.name == *name)
                    .map(|(index, field)| (index, field.ty.clone()))
                    .ok_or_else(|| {
                        diag(
                            "VUE-CG-032",
                            format!("field '{name}' tidak dikenal pada '{struct_name}'"),
                            *span,
                        )
                    })?;
                let result = self.id();
                self.out.push_str(&format!(
                    "  {result} = extractvalue {} {aggregate}, {index}\n",
                    llty(&base_ty)
                ));
                (result, field_ty)
            }
            Expr::Call(n, args, sp) => {
                if n == "vout" {
                    return Err(diag("VUE-CG-006", "vout harus berupa statement", *sp));
                }
                if n == "pastikan" {
                    let (condition, _) = self.expr(&args[0], env)?;
                    let passed = self.id().trim_start_matches('%').to_owned();
                    let failed = self.id().trim_start_matches('%').to_owned();
                    self.out.push_str(&format!("  br i1 {condition}, label %{passed}, label %{failed}\n{failed}:\n  call void @llvm.trap()\n  unreachable\n{passed}:\n"));
                    return Ok(("0".into(), Type::Void));
                }
                let sig = self
                    .functions
                    .get(n)
                    .cloned()
                    .or_else(|| builtin_signature(n))
                    .ok_or_else(|| diag("VUE-CG-007", "fungsi tidak ditemukan", *sp))?;
                let mut av = Vec::new();
                for (a, t) in args.iter().zip(&sig.params) {
                    let (v, _) = self.expr(a, env)?;
                    av.push(format!("{} {v}", llty(t)))
                }
                if sig.result == Type::Void {
                    self.out
                        .push_str(&format!("  call void @vie_{n}({})\n", av.join(", ")));
                    ("0".into(), Type::Void)
                } else {
                    let id = self.id();
                    self.out.push_str(&format!(
                        "  {id} = call {} @vie_{n}({})\n",
                        llty(&sig.result),
                        av.join(", ")
                    ));
                    (id, sig.result)
                }
            }
            Expr::Move { value, .. } | Expr::Borrow { value, .. } => self.expr(value, env)?,
            Expr::Unary { op, value, span } => {
                let (v, t) = self.expr(value, env)?;
                let id = self.id();
                match op {
                    UnaryOp::Neg if t == Type::F64 => {
                        self.out.push_str(&format!("  {id} = fneg double {v}\n"))
                    }
                    UnaryOp::Neg => self
                        .out
                        .push_str(&format!("  {id} = sub {} 0, {v}\n", llty(&t))),
                    UnaryOp::Not => self.out.push_str(&format!("  {id} = xor i1 {v}, true\n")),
                    UnaryOp::Deref => {
                        let Type::Reference { referent, .. } = t else {
                            return Err(diag(
                                "VUE-REF-009",
                                "dereference memerlukan reference type",
                                *span,
                            ));
                        };
                        self.out
                            .push_str(&format!("  {id} = load {}, ptr {v}\n", llty(&referent)));
                        return Ok((id, *referent));
                    }
                }
                (id, t)
            }
            Expr::Binary {
                op,
                left,
                right,
                span: _,
            } => {
                let (a, t) = self.expr(left, env)?;
                let (b, _) = self.expr(right, env)?;
                let id = self.id();
                let floating = t == Type::F64;
                let (ins, ty): (&str, String) = match op {
                    BinaryOp::Add if floating => ("fadd", "double".to_owned()),
                    BinaryOp::Sub if floating => ("fsub", "double".to_owned()),
                    BinaryOp::Mul if floating => ("fmul", "double".to_owned()),
                    BinaryOp::Div if floating => ("fdiv", "double".to_owned()),
                    BinaryOp::Mod if floating => ("frem", "double".to_owned()),
                    BinaryOp::Eq if floating => ("fcmp oeq", "double".to_owned()),
                    BinaryOp::Ne if floating => ("fcmp une", "double".to_owned()),
                    BinaryOp::Lt if floating => ("fcmp olt", "double".to_owned()),
                    BinaryOp::Le if floating => ("fcmp ole", "double".to_owned()),
                    BinaryOp::Gt if floating => ("fcmp ogt", "double".to_owned()),
                    BinaryOp::Ge if floating => ("fcmp oge", "double".to_owned()),
                    BinaryOp::Add => ("add", llty(&t)),
                    BinaryOp::Sub => ("sub", llty(&t)),
                    BinaryOp::Mul => ("mul", llty(&t)),
                    BinaryOp::Div => ("sdiv", llty(&t)),
                    BinaryOp::Mod => ("srem", llty(&t)),
                    BinaryOp::Eq => ("icmp eq", llty(&t)),
                    BinaryOp::Ne => ("icmp ne", llty(&t)),
                    BinaryOp::Lt => ("icmp slt", llty(&t)),
                    BinaryOp::Le => ("icmp sle", llty(&t)),
                    BinaryOp::Gt => ("icmp sgt", llty(&t)),
                    BinaryOp::Ge => ("icmp sge", llty(&t)),
                    BinaryOp::And => ("and", "i1".to_owned()),
                    BinaryOp::Or => ("or", "i1".to_owned()),
                };
                self.out
                    .push_str(&format!("  {id} = {ins} {ty} {a}, {b}\n"));
                let outty = if matches!(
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
                    t
                };
                (id, outty)
            }
        })
    }
}
pub(crate) fn llty(t: &Type) -> String {
    match t {
        Type::Void => "void".into(),
        Type::I32 => "i32".into(),
        Type::I64 => "i64".into(),
        Type::F64 => "double".into(),
        Type::Bool => "i1".into(),
        Type::Text => "ptr".into(),
        Type::Char => "i32".into(),
        Type::Struct(name) => format!(
            "%vie.struct.{}",
            name.bytes().map(|b| format!("{b:02x}")).collect::<String>()
        ),
        // Referensi internal dilayout sebagai pointer. Validasi signature menolak
        // reference ABI sampai provenance dan lifetime lintas fungsi tersedia.
        Type::Reference { .. } => "ptr".into(),
    }
}

/// Konfigurasi target LLVM untuk backend native Unicorn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetConfig {
    pub triple: String,
    pub data_layout: String,
}

impl TargetConfig {
    /// Mendeteksi target host dan meminta data layout langsung dari Clang.
    pub fn host() -> Result<Self, String> {
        use std::process::Stdio;

        let clang = std::env::var("CLANG").unwrap_or_else(|_| "clang".into());

        let output = Command::new(&clang)
            .arg("-dumpmachine")
            .output()
            .map_err(|e| format!("Clang tidak tersedia ({clang}): {e}"))?;

        if !output.status.success() {
            return Err("Clang gagal mengidentifikasi target host".into());
        }

        let triple = String::from_utf8_lossy(&output.stdout).trim().to_owned();

        if triple.is_empty() || triple.contains(['\n', '\r', '"']) {
            return Err("Clang mengembalikan target host tidak valid".into());
        }

        let mut child = Command::new(&clang)
            .arg(format!("--target={triple}"))
            .args(["-x", "c", "-S", "-emit-llvm", "-o", "-", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Gagal menjalankan probe target Clang: {e}"))?;

        {
            use std::io::Write;
            let stdin = child
                .stdin
                .as_mut()
                .ok_or_else(|| "stdin probe Clang tidak tersedia".to_string())?;
            stdin
                .write_all(b"int main(void) { return 0; }\n")
                .map_err(|e| format!("Gagal mengirim probe ke Clang: {e}"))?;
        }

        let probe = child
            .wait_with_output()
            .map_err(|e| format!("Gagal membaca hasil probe Clang: {e}"))?;

        if !probe.status.success() {
            return Err(format!(
                "Probe LLVM target gagal: {}",
                String::from_utf8_lossy(&probe.stderr).trim()
            ));
        }

        let ir = String::from_utf8_lossy(&probe.stdout);

        let extract = |prefix: &str| -> Option<String> {
            ir.lines()
                .find(|line| line.starts_with(prefix))
                .and_then(|line| line.split_once('"').map(|(_, rest)| rest))
                .and_then(|rest| rest.split_once('"').map(|(value, _)| value.to_owned()))
        };

        let probed_triple = extract("target triple = ")
            .ok_or_else(|| "Probe Clang tidak menghasilkan target triple".to_string())?;

        let data_layout = extract("target datalayout = ")
            .ok_or_else(|| "Probe Clang tidak menghasilkan target datalayout".to_string())?;

        if probed_triple != triple {
            return Err(format!(
                "Target probe tidak konsisten: host '{triple}', probe '{probed_triple}'"
            ));
        }

        Ok(Self {
            triple,
            data_layout,
        })
    }
}

pub fn build_native(ir: &IrModule, output: &std::path::Path) -> Result<(), String> {
    build_native_profile(ir, output, false)
}

pub fn build_native_profile(
    ir: &IrModule,
    output: &std::path::Path,
    release: bool,
) -> Result<(), String> {
    let target = TargetConfig::host()?;
    build_native_with_target(ir, output, release, &target)
}

/// Membangun executable native dengan target yang sudah diverifikasi.
pub fn build_native_with_target(
    ir: &IrModule,
    output: &std::path::Path,
    release: bool,
    target: &TargetConfig,
) -> Result<(), String> {
    build_native_generated(ir, output, release, target, llvm_ir)
}

/// Jalur referensi sementara untuk backend AST lama.
pub fn build_native_ast(ir: &IrModule, output: &std::path::Path) -> Result<(), String> {
    let target = TargetConfig::host()?;
    build_native_generated(ir, output, false, &target, llvm_ir_ast)
}

fn build_native_generated(
    ir: &IrModule,
    output: &std::path::Path,
    release: bool,
    target: &TargetConfig,
    generate: fn(&IrModule) -> Result<String, Diagnostic>,
) -> Result<(), String> {
    if target.triple.is_empty()
        || target.triple.contains(['\n', '\r', '"'])
        || target.data_layout.is_empty()
        || target.data_layout.contains(['\n', '\r', '"'])
    {
        return Err("Konfigurasi target LLVM tidak valid".into());
    }

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut text = generate(ir).map_err(|e| e.to_string())?;

    if text.lines().any(|line| {
        line.starts_with("target triple = ") || line.starts_with("target datalayout = ")
    }) {
        return Err(
            "Generator LLVM IR sudah memiliki metadata target; metadata ganda ditolak".into(),
        );
    }

    text.insert_str(
        0,
        &format!(
            "target datalayout = \"{}\"\ntarget triple = \"{}\"\n",
            target.data_layout, target.triple
        ),
    );

    let clang = std::env::var("CLANG").unwrap_or_else(|_| "clang".into());

    let temp_dir = std::env::temp_dir().join(format!(
        "vie-{}-{}",
        std::process::id(),
        NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)
    ));

    std::fs::create_dir(&temp_dir).map_err(|e| e.to_string())?;

    let temp = temp_dir.join("module.ll");

    let result = (|| {
        std::fs::write(&temp, text).map_err(|e| e.to_string())?;

        let mut command = Command::new(&clang);
        command.args([&format!("--target={}", target.triple), "-x", "ir", "-g0"]);
        command.arg(if release { "-O2" } else { "-O0" });

        let status = command
            .arg(&temp)
            .arg("-o")
            .arg(output)
            .status()
            .map_err(|e| format!("Gagal menjalankan Clang: {e}"))?;

        if status.success() {
            Ok(())
        } else {
            Err(format!("Clang backend gagal dengan status {status}"))
        }
    })();

    let _ = std::fs::remove_file(&temp);
    let _ = std::fs::remove_dir(&temp_dir);

    result
}

#[cfg(all(test, not(feature = "strict-hir")))]
mod tests {
    use super::*;
    use vie_syntax::parse;
    #[test]
    fn perify_rejects_use_after_move() {
        let p=parse("fungsi utama() hasil void { buat sumber: teks = \"data\"; buat tujuan: teks = akuisisi sumber; vout(sumber) }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-PERIFY-001")
    }
    #[test]
    fn hir_lowering_preserves_types_bindings_spans_and_control_flow() {
        let program = parse("modul sampel fungsi tambah(a: i32, b: i32) hasil i32 { ubah x: i32 = a + b; jika benar { x = tambah(x, 1) } jika tidak { selama salah { lanjutkan } } kembalikan x } fungsi utama() hasil void { vout(tambah(20, 22)) }").unwrap();
        let ir = compile(&program).unwrap();
        verify_ir(&ir).unwrap();
        assert_eq!(ir.hir.modul.as_deref(), Some("sampel"));
        let function = &ir.hir.functions[0];
        assert_eq!(function.params.len(), 2);
        assert_eq!(function.result, Type::I32);
        let HirStmtKind::Let { binding, value } = &function.body.statements[0].kind else {
            panic!("binding HIR diharapkan")
        };
        assert_eq!(binding.ty, Type::I32);
        assert!(binding.id != function.params[0].id);
        assert_eq!(value.ty, Type::I32);
        assert!(value.span.baris > 0);
        assert!(matches!(
            function.body.statements[1].kind,
            HirStmtKind::If { .. }
        ));
    }

    #[test]
    fn hir_lowering_memberi_diagnostic_dengan_span_untuk_binding_tidak_dikenal() {
        let mut parsed = parse("fungsi utama() hasil void { vout(1) }").unwrap();
        let Stmt::Print(expr, _) = &mut parsed.functions[0].body[0] else {
            panic!("output diharapkan")
        };
        let span = match expr {
            Expr::Int(_, span) | Expr::Float(_, span) => *span,
            _ => unreachable!(),
        };
        *expr = Expr::Name("hilang".into(), span);
        let error = hir::lower(&parsed, &HashMap::new()).unwrap_err();
        assert_eq!(error.kode, "VUE-HIR-001");
        assert_eq!(error.baris, span.baris);
    }

    #[test]
    fn hir_verifier_menolak_kendali_loop_dan_jalur_return_yang_tidak_valid() {
        let parsed = parse("fungsi utama() hasil void { vout(1) }").unwrap();
        let mut outside_loop = compile(&parsed).unwrap();
        outside_loop.hir.functions[0].body.statements[0].kind = HirStmtKind::Break;
        assert_eq!(verify_ir(&outside_loop).unwrap_err().kode, "VUE-HIR-015");

        let mut missing_return = compile(&parsed).unwrap();
        missing_return.hir.functions[0].result = Type::I32;
        assert_eq!(verify_ir(&missing_return).unwrap_err().kode, "VUE-HIR-036");
    }

    #[test]
    fn hir_verifier_menolak_arity_panggilan_yang_diubah() {
        let parsed = parse("fungsi nilai(x: i32) hasil i32 { kembalikan x } fungsi utama() hasil void { vout(nilai(1)) }").unwrap();
        let mut ir = compile(&parsed).unwrap();
        let HirStmtKind::Print(HirExpr {
            kind: HirExprKind::Call { args, .. },
            ..
        }) = &mut ir.hir.functions[1].body.statements[0].kind
        else {
            panic!("panggilan HIR diharapkan")
        };
        args.clear();
        assert_eq!(verify_ir(&ir).unwrap_err().kode, "VUE-HIR-021");
    }

    #[test]
    fn hir_verifier_menolak_referensi_binding_tidak_valid_dan_tipe_salah() {
        let parsed = parse("fungsi utama() hasil void { buat x: i32 = 1; vout(x) }").unwrap();
        let mut ir = compile(&parsed).unwrap();
        let HirStmtKind::Print(HirExpr {
            kind: HirExprKind::Local(id),
            ..
        }) = &mut ir.hir.functions[0].body.statements[1].kind
        else {
            panic!("local HIR diharapkan")
        };
        *id = u32::MAX;
        assert_eq!(verify_ir(&ir).unwrap_err().kode, "VUE-HIR-007");

        let mut typed = compile(&parsed).unwrap();
        let HirStmtKind::Let { binding, .. } = &mut typed.hir.functions[0].body.statements[0].kind
        else {
            panic!("let HIR diharapkan")
        };
        binding.ty = Type::Bool;
        assert_eq!(verify_ir(&typed).unwrap_err().kode, "VUE-HIR-008");
    }

    #[test]
    fn perify_accepts_move_into_new_owner() {
        let p = parse("fungsi utama() hasil void { buat sumber: teks = \"data\"; buat tujuan: teks = akuisisi sumber; vout(tujuan) }").unwrap();
        assert!(compile(&p).is_ok());
    }
    #[test]
    fn perify_rejects_use_after_move_at_branch_join() {
        let p = parse(
            "fungsi utama() hasil void { buat sumber: teks = \"data\"; jika benar { buat tujuan: teks = akuisisi sumber } jika tidak {} vout(sumber) }",
        )
        .unwrap();
        let galat = compile(&p).unwrap_err();
        assert_eq!(galat.kode, "VUE-PERIFY-001");
        assert!(galat.pesan.contains("mungkin sudah dipindahkan"));
    }
    #[test]
    fn perify_rejects_use_after_move_after_loop() {
        let p = parse(
            "fungsi utama() hasil void { buat sumber: teks = \"data\"; selama salah { buat tujuan: teks = akuisisi sumber } vout(sumber) }",
        )
        .unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-PERIFY-001");
    }
    #[test]
    fn perify_accepts_move_in_branch_when_source_is_not_reused() {
        let p = parse(
            "fungsi utama() hasil void { buat sumber: teks = \"data\"; jika benar { buat tujuan: teks = akuisisi sumber; vout(tujuan) } jika tidak {} }",
        )
        .unwrap();
        assert!(compile(&p).is_ok());
    }
    #[test]
    fn type_mismatch_rejected() {
        let p = parse("fungsi utama() hasil void { buat x: i32 = benar }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-001")
    }
    #[test]
    fn void_function_parameters_are_rejected_before_llvm_lowering() {
        let p =
            parse("fungsi terima(nilai: void) hasil void {} fungsi utama() hasil void {}").unwrap();
        let error = compile(&p).expect_err("void cannot be a function parameter type");
        assert_eq!(error.kode, "VUE-TYPE-021");
    }

    #[test]
    fn f64_does_not_implicitly_convert_from_integer() {
        let p = parse("fungsi utama() hasil void { buat x: f64 = 1 }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-001");
        let p = parse("fungsi utama() hasil void { vout(1.0 + 1) }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-013");
    }
    #[test]
    fn void_value_cannot_be_printed() {
        let p = parse("fungsi kosong() hasil void {} fungsi utama() hasil void { vout(kosong()) }")
            .unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-018");
    }
    #[test]
    fn missing_return_path_rejected_during_check() {
        let p = parse(
            "fungsi f() hasil i32 { jika benar { kembalikan 1 } } fungsi utama() hasil void {}",
        )
        .unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-SEM-011");
    }
    #[test]
    fn unknown_name_rejected_by_resolver() {
        let p = parse("fungsi utama() hasil void { vout(hilang) }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-SEM-008");
    }
    #[test]
    fn non_boolean_condition_rejected() {
        let p = parse("fungsi utama() hasil void { jika 1 {} }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-006");
    }
    #[test]
    fn struct_equality_is_rejected_before_llvm_lowering() {
        let p = parse(
            "struktur Pair { value: i32, } fungsi utama() hasil void { buat left: Pair = Pair { value: 7 }; buat right: Pair = Pair { value: 7 }; jika left == right {} }",
        )
        .unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-014");
    }
    #[test]
    fn immutable_write_rejected() {
        let p = parse("fungsi utama() hasil void { buat x: i32 = 1; x = 2 }").unwrap();
        assert_eq!(compile(&p).unwrap_err().kode, "VUE-TYPE-002")
    }
    #[test]
    fn native_ir_has_entry() {
        let p = parse("fungsi utama() hasil void { vout(12) }").unwrap();
        let ir = compile(&p).unwrap();
        assert!(llvm_ir(&ir).unwrap().contains("define i32 @main()"))
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;
    use vie_syntax::parse;
    #[test]
    fn native_loop_runs() {
        let p = parse(
            "fungsi utama() hasil void { ubah n: i32 = 0; selama n < 3 { vout(n); n = n + 1 } }",
        )
        .unwrap();
        let ir = compile(&p).unwrap();
        let out = std::env::temp_dir().join(format!(
            "vie-test-loop-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let r = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert!(r.status.success());
        assert_eq!(String::from_utf8_lossy(&r.stdout), "0\n1\n2\n")
    }
    #[test]
    fn f64_values_compile_and_run_natively() {
        let source = "fungsi kaliDua(x: f64) hasil f64 { kembalikan x * 2.0 } fungsi utama() hasil void { buat dasar: f64 = 1.25; ubah keluaran: f64 = 3.5; keluaran = keluaran - dasar; vout(kaliDua(keluaran)); jika kaliDua(2.0) >= 3.0 { vout(-0.5) } vout(0.00000000000000000001); buat tidak_angka: f64 = 0.0 / 0.0; jika tidak_angka != tidak_angka { vout(1) } jika tidak { vout(0) } jika tidak_angka == tidak_angka { vout(0) } jika tidak { vout(1) } jika tidak_angka < tidak_angka { vout(0) } jika tidak { vout(1) } verr(-0.25) }";
        let program = parse(source).unwrap();
        let ir = compile(&program).unwrap();
        let out = std::env::temp_dir().join(format!(
            "vie-f64-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let run = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert!(run.status.success());
        assert_eq!(
            String::from_utf8_lossy(&run.stdout),
            "4.5\n-0.5\n9.9999999999999995e-21\n1\n1\n1\n"
        );
        assert_eq!(String::from_utf8_lossy(&run.stderr), "-0.25\n");
    }

    #[test]
    fn hir_removes_statements_after_return_and_fully_terminating_if() {
        let program = parse(
            "fungsi nilai(pilih: bool) hasil i32 { jika pilih { kembalikan 1 } jika tidak { kembalikan 2 } kembalikan 3 } fungsi awal() hasil i32 { kembalikan 7; kembalikan 9 } fungsi utama() hasil void { vout(nilai(benar)); vout(awal()) }",
        )
        .unwrap();
        let ir = compile(&program).unwrap();
        assert_eq!(ir.hir.functions[0].body.statements.len(), 1);
        assert!(matches!(
            ir.hir.functions[0].body.statements[0].kind,
            HirStmtKind::If { .. }
        ));
        assert_eq!(ir.hir.functions[1].body.statements.len(), 1);
        assert!(matches!(
            ir.hir.functions[1].body.statements[0].kind,
            HirStmtKind::Return(Some(_))
        ));
        let llvm = llvm_ir(&ir).unwrap();
        assert!(!llvm.contains("ret i32 3"));
        assert!(!llvm.contains("ret i32 9"));
    }

    #[test]
    fn hir_folds_boolean_unary_comparison_and_i64_arithmetic() {
        let source = "fungsi utama() hasil void { jika bukan (1 >= 2 dan 4 < 3) { vout(5000000000 + 5000000007) } jika tidak { vout(0) } }";
        let program = parse(source).unwrap();
        let ir = compile(&program).unwrap();
        let HirStmtKind::If { cond, yes, .. } = &ir.hir.functions[0].body.statements[0].kind else {
            panic!("expected conditional in optimized HIR");
        };
        assert_eq!(cond.kind, HirExprKind::Bool(true));
        let HirStmtKind::Print(value) = &yes.statements[0].kind else {
            panic!("expected output in selected branch");
        };
        assert_eq!(value.kind, HirExprKind::Int(10_000_000_007));

        let out = std::env::temp_dir().join(format!(
            "vie-hir-fold-mixed-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let run = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert!(run.status.success());
        assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "10000000007");
    }

    #[test]
    fn i32_constant_folding_wraps_at_32_bits() {
        let p = parse("fungsi utama() hasil void { vout(2147483647 + 1) }").unwrap();
        let ir = compile(&p).unwrap();
        let out = std::env::temp_dir().join(format!(
            "vie-i32-overflow-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let r = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert_eq!(String::from_utf8_lossy(&r.stdout).trim(), "-2147483648");
    }
    #[test]
    fn native_i64_literal_runs() {
        let p = parse("fungsi utama() hasil void { buat n: i64 = 5000000000; vout(n) }").unwrap();
        let ir = compile(&p).unwrap();
        let out = std::env::temp_dir().join(format!(
            "vie-i64-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let r = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert_eq!(String::from_utf8_lossy(&r.stdout).trim(), "5000000000");
    }
    #[test]
    fn native_error_stream_runs() {
        let p = parse("fungsi utama() hasil void { verr(\"peringatan\") }").unwrap();
        let ir = compile(&p).unwrap();
        let out = std::env::temp_dir().join(format!(
            "vie-test-stderr-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let r = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert!(r.status.success());
        assert_eq!(String::from_utf8_lossy(&r.stderr).trim(), "peringatan");
    }
    #[test]
    fn native_executable_runs() {
        let p=parse("fungsi jumlah(a: i32, b: i32) hasil i32 { kembalikan a + b } fungsi utama() hasil void { vout(jumlah(20, 22)); mtk.tambah(3, 4) hasil vout() selesai }").unwrap();
        let ir = compile(&p).unwrap();
        let out = std::env::temp_dir().join(format!(
            "vie-test-native-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        build_native(&ir, &out).unwrap();
        let r = std::process::Command::new(&out).output().unwrap();
        let _ = std::fs::remove_file(out);
        assert!(r.status.success());
        assert_eq!(String::from_utf8_lossy(&r.stdout).trim(), "42\n7")
    }
}
