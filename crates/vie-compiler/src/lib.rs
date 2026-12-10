//! Pipeline semantik, Perify, IR, optimasi, dan backend native LLVM.
use std::collections::HashMap;
#[cfg(not(feature = "strict-hir"))]
use std::collections::HashSet;
pub mod hir;
mod llvm_hir;
mod perify;
pub use hir::{
    BindingId, HirBinding, HirBlock, HirExpr, HirExprKind, HirFunction, HirLoanId, HirModule,
    HirStmt, HirStmtKind, NodeId,
};
use std::fmt;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP_FILE: AtomicU64 = AtomicU64::new(0);
use vie_syntax::{BinaryOp, Expr, Function, Program, Stmt, Type, UnaryOp};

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
        let (ast, hir_result) = perify::compare_ast_hir(source, lowered);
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
    let sigs = signatures(p)?;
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
        check_block(&f.body, &mut env, &sigs, &f.result, 0, &mut nama_scope)?;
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
    for source in &p.functions {
        let hir_function = hir
            .functions
            .iter()
            .find(|candidate| candidate.name == source.name)
            .expect("lowering mempertahankan nama fungsi");
        let ast_result = perify::analyze(source);
        let hir_result = perify::analyze_hir(hir_function);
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
    for function in &hir.functions {
        perify::analyze_hir(function)?;
    }
    for function in &mut hir.functions {
        fold_hir_block(&mut function.body);
    }
    hir::verify(&hir)?;
    Ok(IrModule {
        functions: Vec::new(),
        hir,
    })
}

#[cfg(not(feature = "strict-hir"))]
fn compatible(expr: &Expr, got: &Type, expected: &Type) -> bool {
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
fn check_block(
    body: &[Stmt],
    env: &mut HashMap<String, (Type, bool, bool)>,
    sigs: &HashMap<String, Signature>,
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
                    && let Expr::Name(owner, _) = &**borrowed
                    && !env
                        .get(owner)
                        .is_some_and(|(_, mutable, moved)| *mutable && !*moved)
                {
                    return Err(diag(
                        "VUE-LOAN-017",
                        format!(
                            "vpinm memerlukan pemilik yang dapat diubah dan masih hidup: '{owner}'"
                        ),
                        *borrow_span,
                    ));
                }
                let vt = expr_type(value, env, sigs)?;
                let declared = ty.clone().unwrap_or(vt.clone());
                if declared == Type::Void {
                    return Err(diag(
                        "VUE-TYPE-017",
                        "binding tidak boleh bertipe void",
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
                if !mutable {
                    return Err(diag(
                        "VUE-TYPE-002",
                        format!("binding '{name}' immutable; gunakan 'ubah'"),
                        *span,
                    ));
                }
                let rhs = expr_type(value, env, sigs)?;
                if !compatible(value, &rhs, &ty) {
                    return Err(diag(
                        "VUE-TYPE-003",
                        format!("assignment bertipe {rhs:?}, target bertipe {ty:?}"),
                        *span,
                    ));
                }
            }
            Stmt::Return(e, sp) => match (e, ret) {
                (None, Type::Void) => {}
                (Some(x), r) => {
                    let t = expr_type(x, env, sigs)?;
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
                let ty = expr_type(e, env, sigs)?;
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
                    if expr_type(e, env, sigs)? != Type::I32 {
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
                if expr_type(cond, env, sigs)? != Type::Bool {
                    return Err(diag(
                        "VUE-TYPE-006",
                        "kondisi 'jika' harus bertipe bool",
                        *span,
                    ));
                }
                let mut a = env.clone();
                let mut nama_a = HashSet::new();
                check_block(yes, &mut a, sigs, ret, loops, &mut nama_a)?;
                let mut b = env.clone();
                let mut nama_b = HashSet::new();
                check_block(no, &mut b, sigs, ret, loops, &mut nama_b)?;
            }
            Stmt::While { cond, body, span } => {
                if expr_type(cond, env, sigs)? != Type::Bool {
                    return Err(diag(
                        "VUE-TYPE-007",
                        "kondisi 'selama' harus bertipe bool",
                        *span,
                    ));
                }
                let mut e = env.clone();
                let mut nama_loop = HashSet::new();
                check_block(body, &mut e, sigs, ret, loops + 1, &mut nama_loop)?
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
                expr_type(e, env, sigs)?;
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
        Expr::Call(n, args, sp) => {
            if n == "vout" {
                if args.len() != 1 {
                    return Err(diag(
                        "VUE-TYPE-008",
                        "vout menerima tepat satu argumen",
                        *sp,
                    ));
                }
                let t = expr_type(&args[0], env, sigs)?;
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
                if expr_type(&args[0], env, sigs)? != Type::Bool {
                    return Err(diag(
                        "VUE-TYPE-020",
                        "kondisi pastikan harus bertipe bool",
                        *sp,
                    ));
                }
                Type::Void
            } else {
                let Some(sig) = sigs.get(n) else {
                    return Err(diag(
                        "VUE-SEM-009",
                        format!("fungsi '{n}' tidak dikenal"),
                        *sp,
                    ));
                };
                if args.len() != sig.params.len() {
                    return Err(diag(
                        "VUE-TYPE-010",
                        format!("fungsi '{n}' meminta {} argumen", sig.params.len()),
                        *sp,
                    ));
                }
                for (a, t) in args.iter().zip(&sig.params) {
                    let got = expr_type(a, env, sigs)?;
                    if !compatible(a, &got, t) {
                        return Err(diag(
                            "VUE-TYPE-011",
                            format!("argumen bertipe {got:?}, diminta {t:?}"),
                            *sp,
                        ));
                    }
                }
                sig.result.clone()
            }
        }
        Expr::Move { value, .. } | Expr::Borrow { value, .. } => expr_type(value, env, sigs)?,
        Expr::Unary { op, value, span } => {
            let t = expr_type(value, env, sigs)?;
            match op {
                UnaryOp::Neg if matches!(t, Type::I32 | Type::I64 | Type::F64) => t,
                UnaryOp::Not if t == Type::Bool => Type::Bool,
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
            let a = expr_type(left, env, sigs)?;
            let b = expr_type(right, env, sigs)?;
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
                BinaryOp::Eq | BinaryOp::Ne if a != Type::Void => Type::Bool,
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
        loops: Vec::new(),
        terminated: false,
        return_type: Type::Void,
    };
    g.out.push_str("@.fmt_i32 = private unnamed_addr constant [4 x i8] c\"%d\\0A\\00\"\n@.fmt_i64 = private unnamed_addr constant [6 x i8] c\"%lld\\0A\\00\"\n@.fmt_f64 = private unnamed_addr constant [7 x i8] c\"%.17g\\0A\\00\"\ndeclare i32 @printf(ptr, ...)\n@stdout = external global ptr\n@stderr = external global ptr\ndeclare i32 @fprintf(ptr, ptr, ...)\ndeclare i32 @fputc(i32, ptr)\ndeclare void @llvm.trap()\n\n");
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
    all.push_str("\ndefine i32 @main() {\nentry:\n  call void @vie_utama()\n  ret i32 0\n}\n");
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
struct AstGenerator {
    out: String,
    strings: Vec<String>,
    next: u64,
    functions: HashMap<String, Signature>,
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
                    value: borrowed, ..
                } = value
                {
                    let Expr::Name(owner, span) = &**borrowed else {
                        return Err(diag(
                            "VUE-CG-021",
                            "backend borrow harus menunjuk binding langsung",
                            Default::default(),
                        ));
                    };
                    let Some((owner_type, owner_ptr, _)) = env.get(owner).cloned() else {
                        return Err(diag(
                            "VUE-CG-022",
                            "owner borrow tidak ditemukan backend",
                            *span,
                        ));
                    };
                    env.insert(name.clone(), (owner_type, owner_ptr, *mutable));
                    return Ok(());
                }
                let t = ty
                    .clone()
                    .unwrap_or(expr_guess(value, env, &self.functions)?);
                let (v, _) = self.expr(value, env)?;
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
                if !m {
                    return Err(diag(
                        "VUE-CG-002",
                        "assignment immutable lolos hingga codegen",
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
            Expr::Unary { op, value, span: _ } => {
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
                let (ins, ty) = match op {
                    BinaryOp::Add if floating => ("fadd", "double"),
                    BinaryOp::Sub if floating => ("fsub", "double"),
                    BinaryOp::Mul if floating => ("fmul", "double"),
                    BinaryOp::Div if floating => ("fdiv", "double"),
                    BinaryOp::Mod if floating => ("frem", "double"),
                    BinaryOp::Eq if floating => ("fcmp oeq", "double"),
                    BinaryOp::Ne if floating => ("fcmp une", "double"),
                    BinaryOp::Lt if floating => ("fcmp olt", "double"),
                    BinaryOp::Le if floating => ("fcmp ole", "double"),
                    BinaryOp::Gt if floating => ("fcmp ogt", "double"),
                    BinaryOp::Ge if floating => ("fcmp oge", "double"),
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
                    BinaryOp::And => ("and", "i1"),
                    BinaryOp::Or => ("or", "i1"),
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
pub(crate) fn llty(t: &Type) -> &'static str {
    match t {
        Type::Void => "void",
        Type::I32 => "i32",
        Type::I64 => "i64",
        Type::F64 => "double",
        Type::Bool => "i1",
        Type::Text => "ptr",
        Type::Char => "i32",
    }
}
fn expr_guess(
    e: &Expr,
    env: &HashMap<String, (Type, String, bool)>,
    sigs: &HashMap<String, Signature>,
) -> Result<Type, Diagnostic> {
    match e {
        Expr::Int(n, _) => Ok(if i32::try_from(*n).is_ok() {
            Type::I32
        } else {
            Type::I64
        }),
        Expr::Bool(..) => Ok(Type::Bool),
        Expr::Float(..) => Ok(Type::F64),
        Expr::Text(..) => Ok(Type::Text),
        Expr::Character(..) => Ok(Type::Char),
        Expr::Name(n, s) => env
            .get(n)
            .map(|x| x.0.clone())
            .ok_or_else(|| diag("VUE-CG-008", "nama tak dikenal", *s)),
        Expr::Call(n, _, s) => sigs
            .get(n)
            .map(|x| x.result.clone())
            .ok_or_else(|| diag("VUE-CG-009", "fungsi tak dikenal", *s)),
        Expr::Unary { value, .. } | Expr::Move { value, .. } | Expr::Borrow { value, .. } => {
            expr_guess(value, env, sigs)
        }
        Expr::Binary { op, .. } => Ok(
            if matches!(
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
                Type::I32
            },
        ),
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
    build_native_with(ir, output, release, llvm_ir)
}
/// Jalur referensi sementara untuk membangun executable dari backend AST lama.
pub fn build_native_ast(ir: &IrModule, output: &std::path::Path) -> Result<(), String> {
    build_native_with(ir, output, false, llvm_ir_ast)
}
fn build_native_with(
    ir: &IrModule,
    output: &std::path::Path,
    release: bool,
    generate: fn(&IrModule) -> Result<String, Diagnostic>,
) -> Result<(), String> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut text = generate(ir).map_err(|e| e.to_string())?;
    let clang = std::env::var("CLANG").unwrap_or_else(|_| "clang".into());
    let target = Command::new(&clang)
        .arg("-dumpmachine")
        .output()
        .map_err(|e| e.to_string())?;
    if !target.status.success() {
        return Err("clang tidak dapat mengidentifikasi target host".into());
    }
    let triple = String::from_utf8_lossy(&target.stdout).trim().to_string();
    text.insert_str(0, &format!("target triple = \"{triple}\"\n"));
    let temp_dir = std::env::temp_dir().join(format!(
        "vie-{}-{}",
        std::process::id(),
        NEXT_TEMP_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&temp_dir).map_err(|e| e.to_string())?;
    // Keep the LLVM input basename stable: Android Clang records it in .debug_line.
    let temp = temp_dir.join("module.ll");
    std::fs::write(&temp, text).map_err(|e| e.to_string())?;
    let mut command = Command::new(clang);
    command.args(["-x", "ir", "-g0"]);
    command.arg(if release { "-O2" } else { "-O0" });
    let result = command
        .arg(temp.to_str().unwrap())
        .arg("-o")
        .arg(output)
        .status()
        .map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&temp);
    let _ = std::fs::remove_dir(&temp_dir);
    let status = result?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("clang backend gagal dengan status {status}"))
    }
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
