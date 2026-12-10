//! LLVM IR generation langsung dari HIR tervalidasi.
use crate::{
    Diagnostic, HirBlock, HirExpr, HirExprKind, HirFunction, HirModule, HirStmt, HirStmtKind,
    IrModule, Signature, Type, diag,
};
use std::collections::HashMap;
use vie_syntax::{BinaryOp, UnaryOp};

#[derive(Clone)]
struct Storage {
    ty: Type,
    ptr: String,
    mutable: bool,
}
struct HirGenerator {
    out: String,
    strings: Vec<String>,
    next: u64,
    signatures: HashMap<String, Signature>,
    loops: Vec<(String, String)>,
    terminated: bool,
    return_type: Type,
}
impl HirGenerator {
    fn new(m: &HirModule) -> Self {
        let signatures = m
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
        Self {
            out: String::new(),
            strings: Vec::new(),
            next: 0,
            signatures,
            loops: Vec::new(),
            terminated: false,
            return_type: Type::Void,
        }
    }
    fn id(&mut self) -> String {
        let n = self.next;
        self.next += 1;
        format!("%v{n}")
    }
    fn label(&mut self) -> String {
        self.id().trim_start_matches('%').to_owned()
    }
    fn module(mut self, m: &HirModule) -> Result<String, Diagnostic> {
        self.out.push_str("@.fmt_i32 = private unnamed_addr constant [4 x i8] c\"%d\\0A\\00\"\n@.fmt_i64 = private unnamed_addr constant [6 x i8] c\"%lld\\0A\\00\"\n@.fmt_f64 = private unnamed_addr constant [7 x i8] c\"%.17g\\0A\\00\"\ndeclare i32 @printf(ptr, ...)\n@stdout = external global ptr\n@stderr = external global ptr\ndeclare i32 @fprintf(ptr, ptr, ...)\ndeclare i32 @fputc(i32, ptr)\ndeclare void @llvm.trap()\n\n");
        for f in &m.functions {
            self.function(f)?;
        }
        let mut output = self.out;
        for (i, s) in self.strings.iter().enumerate() {
            output.push_str(&format!(
                "@.str{i} = private unnamed_addr constant [{} x i8] c\"{}\\00\"\n",
                s.len() + 1,
                super::llvm_escape(s)
            ));
        }
        output.push_str(super::CHAR_PRINTER);
        output
            .push_str("\ndefine i32 @main() {\nentry:\n  call void @vie_utama()\n  ret i32 0\n}\n");
        Ok(output)
    }
    fn function(&mut self, f: &HirFunction) -> Result<(), Diagnostic> {
        self.return_type = f.result.clone();
        let params = f
            .params
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{} %arg{i}", super::llty(&p.ty)))
            .collect::<Vec<_>>()
            .join(", ");
        self.out.push_str(&format!(
            "define {} @vie_{}({params}) {{\nentry:\n",
            super::llty(&f.result),
            f.name
        ));
        let mut env = HashMap::new();
        for (i, p) in f.params.iter().enumerate() {
            let slot = self.id();
            self.out.push_str(&format!(
                "  {slot} = alloca {}\n  store {} %arg{i}, ptr {slot}\n",
                super::llty(&p.ty),
                super::llty(&p.ty)
            ));
            env.insert(
                p.id,
                Storage {
                    ty: p.ty.clone(),
                    ptr: slot,
                    mutable: p.mutable,
                },
            );
        }
        self.terminated = false;
        self.block(&f.body, &mut env)?;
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
    fn block(&mut self, b: &HirBlock, env: &mut HashMap<u32, Storage>) -> Result<(), Diagnostic> {
        for s in &b.statements {
            self.stmt(s, env)?;
        }
        Ok(())
    }
    fn stmt(&mut self, s: &HirStmt, env: &mut HashMap<u32, Storage>) -> Result<(), Diagnostic> {
        if self.terminated {
            return Ok(());
        }
        match &s.kind {
            HirStmtKind::Let { binding, value } => {
                if let HirExprKind::Borrow { value: owner, .. } = &value.kind {
                    let HirExprKind::Local(owner_id) = owner.kind else {
                        return Err(diag(
                            "VUE-CG-021",
                            "peminjaman HIR backend harus menunjuk binding langsung",
                            value.span,
                        ));
                    };
                    let Some(owner_storage) = env.get(&owner_id).cloned() else {
                        return Err(diag(
                            "VUE-CG-022",
                            "binding pemilik peminjaman tidak ditemukan backend",
                            owner.span,
                        ));
                    };
                    env.insert(
                        binding.id,
                        Storage {
                            ty: owner_storage.ty,
                            ptr: owner_storage.ptr,
                            mutable: binding.mutable,
                        },
                    );
                    return Ok(());
                }
                let (value, _) = self.expr(value, env)?;
                let ptr = self.id();
                self.out.push_str(&format!(
                    "  {ptr} = alloca {}\n  store {} {value}, ptr {ptr}\n",
                    super::llty(&binding.ty),
                    super::llty(&binding.ty)
                ));
                env.insert(
                    binding.id,
                    Storage {
                        ty: binding.ty.clone(),
                        ptr,
                        mutable: binding.mutable,
                    },
                );
            }
            HirStmtKind::Assign { target, value } => {
                // Evaluasi RHS sekali; pakai nilai dan tipe hasil yang sama.
                let (result, observed_type) = self.expr(value, env)?;
                let Some(slot) = env.get(target).cloned() else {
                    return Err(diag(
                        "VUE-CG-023",
                        "target binding assignment tidak ditemukan",
                        s.span,
                    ));
                };
                if !slot.mutable {
                    return Err(diag(
                        "VUE-CG-002",
                        "assignment ke binding immutable lolos sampai codegen HIR",
                        s.span,
                    ));
                }
                if slot.ty != observed_type
                    && !(slot.ty == Type::I64 && matches!(value.kind, HirExprKind::Int(_)))
                {
                    return Err(diag(
                        "VUE-CG-003",
                        "tipe assignment HIR berbeda dari binding",
                        s.span,
                    ));
                }
                self.out.push_str(&format!(
                    "  store {} {result}, ptr {}\n",
                    super::llty(&slot.ty),
                    slot.ptr
                ));
            }
            HirStmtKind::Return(value) => {
                if let Some(value) = value {
                    let (result, ty) = self.expr(value, env)?;
                    let out_ty = if self.return_type == Type::I64
                        && matches!(value.kind, HirExprKind::Int(_))
                    {
                        Type::I64
                    } else {
                        ty
                    };
                    self.out
                        .push_str(&format!("  ret {} {result}\n", super::llty(&out_ty)));
                } else {
                    self.out.push_str("  ret void\n");
                }
                self.terminated = true;
            }
            HirStmtKind::LibraryCall {
                module,
                operation,
                args,
            } => {
                if args.len() < 2 {
                    return Err(diag(
                        "VUE-CG-010",
                        "intrinsik memerlukan dua argumen pada codegen HIR",
                        s.span,
                    ));
                }
                let (a, _) = self.expr(&args[0], env)?;
                let (b, _) = self.expr(&args[1], env)?;
                let Some(intrinsic) = vie_stdlib::cari(module, operation) else {
                    return Err(diag("VUE-CG-010", "intrinsik tidak terdaftar", s.span));
                };
                let result = self.id();
                let op = intrinsic.nama_ir();
                self.out.push_str(&format!("  {result} = {op} i32 {a}, {b}\n  call i32 (ptr, ...) @printf(ptr getelementptr inbounds ([4 x i8], ptr @.fmt_i32, i64 0, i64 0), i32 {result})\n"));
            }
            HirStmtKind::Print(e) | HirStmtKind::PrintErr(e) => {
                self.print(e, env, matches!(s.kind, HirStmtKind::PrintErr(_)))?
            }
            HirStmtKind::Expr(e) => {
                self.expr(e, env)?;
            }
            HirStmtKind::If { cond, yes, no } => {
                let (condition, _) = self.expr(cond, env)?;
                let yes_label = self.label();
                let no_label = self.label();
                let end_label = self.label();
                self.out.push_str(&format!(
                    "  br i1 {condition}, label %{yes_label}, label %{no_label}\n{yes_label}:\n"
                ));
                let mut yes_env = env.clone();
                self.terminated = false;
                self.block(yes, &mut yes_env)?;
                let yes_terminated = self.terminated;
                if !yes_terminated {
                    self.out.push_str(&format!("  br label %{end_label}\n"));
                }
                self.out.push_str(&format!("{no_label}:\n"));
                let mut no_env = env.clone();
                self.terminated = false;
                self.block(no, &mut no_env)?;
                let no_terminated = self.terminated;
                if !no_terminated {
                    self.out.push_str(&format!("  br label %{end_label}\n"));
                }
                if yes_terminated && no_terminated {
                    self.terminated = true
                } else {
                    self.out.push_str(&format!("{end_label}:\n"));
                    self.terminated = false
                }
            }
            HirStmtKind::Loop { cond, body } => {
                let condition_label = self.label();
                let body_label = self.label();
                let end_label = self.label();
                self.out.push_str(&format!(
                    "  br label %{condition_label}\n{condition_label}:\n"
                ));
                let (condition, _) = self.expr(cond, env)?;
                self.out.push_str(&format!(
                    "  br i1 {condition}, label %{body_label}, label %{end_label}\n{body_label}:\n"
                ));
                self.loops
                    .push((end_label.clone(), condition_label.clone()));
                let mut body_env = env.clone();
                self.terminated = false;
                self.block(body, &mut body_env)?;
                if !self.terminated {
                    self.out
                        .push_str(&format!("  br label %{condition_label}\n"));
                }
                self.loops.pop();
                self.out.push_str(&format!("{end_label}:\n"));
                self.terminated = false;
            }
            HirStmtKind::Break => {
                let Some((end, _)) = self.loops.last() else {
                    return Err(diag(
                        "VUE-CG-004",
                        "break di luar loop pada codegen HIR",
                        s.span,
                    ));
                };
                self.out.push_str(&format!("  br label %{end}\n"));
                self.terminated = true;
            }
            HirStmtKind::Continue => {
                let Some((_, condition)) = self.loops.last() else {
                    return Err(diag(
                        "VUE-CG-005",
                        "continue di luar loop pada codegen HIR",
                        s.span,
                    ));
                };
                self.out.push_str(&format!("  br label %{condition}\n"));
                self.terminated = true;
            }
            HirStmtKind::EndBorrow { .. } => {}
        }
        Ok(())
    }
    fn print(
        &mut self,
        e: &HirExpr,
        env: &HashMap<u32, Storage>,
        is_err: bool,
    ) -> Result<(), Diagnostic> {
        let (value, ty) = self.expr(e, env)?;
        let (name, stream) = if is_err {
            let p = self.id();
            self.out
                .push_str(&format!("  {p} = load ptr, ptr @stderr\n"));
            ("fprintf", format!("ptr {p}, "))
        } else {
            ("printf", String::new())
        };
        if ty == Type::Char {
            let stream_ptr = if is_err {
                stream.trim_end_matches(", ").to_owned()
            } else {
                let ptr = self.id();
                self.out
                    .push_str(&format!("  {ptr} = load ptr, ptr @stdout\n"));
                format!("ptr {ptr}")
            };
            self.out.push_str(&format!(
                "  call void @vie_print_char(i32 {value}, {stream_ptr})\n"
            ));
            return Ok(());
        }
        match ty{Type::Text=>{let fmt=self.strptr("%s\n");self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr {fmt}, ptr {value})\n"));},Type::I64=>self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([6 x i8], ptr @.fmt_i64, i64 0, i64 0), i64 {value})\n")),Type::F64=>self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([7 x i8], ptr @.fmt_f64, i64 0, i64 0), double {value})\n")),Type::Bool=>{let wide=self.id();self.out.push_str(&format!("  {wide} = zext i1 {value} to i32\n  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([4 x i8], ptr @.fmt_i32, i64 0, i64 0), i32 {wide})\n"));},_=>self.out.push_str(&format!("  call i32 (ptr, ...) @{name}({stream}ptr getelementptr inbounds ([4 x i8], ptr @.fmt_i32, i64 0, i64 0), i32 {value})\n"))}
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
        e: &HirExpr,
        env: &HashMap<u32, Storage>,
    ) -> Result<(String, Type), Diagnostic> {
        Ok(match &e.kind {
            HirExprKind::Int(n) => (n.to_string(), e.ty.clone()),
            HirExprKind::Float(n) => (super::llvm_float(*n), Type::F64),
            HirExprKind::Character(c) => ((*c as u32).to_string(), Type::Char),
            HirExprKind::Bool(b) => ((if *b { "1" } else { "0" }).into(), Type::Bool),
            HirExprKind::Text(s) => {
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
            HirExprKind::Local(id) => {
                let Some(slot) = env.get(id) else {
                    return Err(diag(
                        "VUE-CG-005",
                        format!("binding HIR {id} tidak ditemukan backend"),
                        e.span,
                    ));
                };
                let value = self.id();
                self.out.push_str(&format!(
                    "  {value} = load {}, ptr {}\n",
                    super::llty(&slot.ty),
                    slot.ptr
                ));
                (value, slot.ty.clone())
            }
            HirExprKind::Call { name, args } => {
                if name == "vout" {
                    return Err(diag("VUE-CG-006", "vout harus berupa statement", e.span));
                }
                if name == "pastikan" {
                    let (condition, _) = self.expr(&args[0], env)?;
                    let passed = self.id().trim_start_matches('%').to_owned();
                    let failed = self.id().trim_start_matches('%').to_owned();
                    self.out.push_str(&format!("  br i1 {condition}, label %{passed}, label %{failed}\n{failed}:\n  call void @llvm.trap()\n  unreachable\n{passed}:\n"));
                    return Ok(("0".into(), Type::Void));
                }
                let sig = self.signatures.get(name).cloned().ok_or_else(|| {
                    diag(
                        "VUE-CG-007",
                        format!("fungsi '{name}' tidak ditemukan backend HIR"),
                        e.span,
                    )
                })?;
                let mut values = Vec::new();
                for (arg, ty) in args.iter().zip(&sig.params) {
                    let (value, _) = self.expr(arg, env)?;
                    values.push(format!("{} {value}", super::llty(ty)));
                }
                if sig.result == Type::Void {
                    self.out
                        .push_str(&format!("  call void @vie_{name}({})\n", values.join(", ")));
                    ("0".into(), Type::Void)
                } else {
                    let value = self.id();
                    self.out.push_str(&format!(
                        "  {value} = call {} @vie_{name}({})\n",
                        super::llty(&sig.result),
                        values.join(", ")
                    ));
                    (value, sig.result)
                }
            }
            HirExprKind::Move(value) | HirExprKind::Borrow { value, .. } => {
                self.expr(value, env)?
            }
            HirExprKind::Unary { op, value } => {
                let (v, ty) = self.expr(value, env)?;
                let result = self.id();
                match op {
                    UnaryOp::Neg if ty == Type::F64 => self
                        .out
                        .push_str(&format!("  {result} = fneg double {v}\n")),
                    UnaryOp::Neg => self
                        .out
                        .push_str(&format!("  {result} = sub {} 0, {v}\n", super::llty(&ty))),
                    UnaryOp::Not => self
                        .out
                        .push_str(&format!("  {result} = xor i1 {v}, true\n")),
                }
                (result, e.ty.clone())
            }
            HirExprKind::Binary { op, left, right } => {
                let (a, ty) = self.expr(left, env)?;
                let (b, _) = self.expr(right, env)?;
                let result = self.id();
                let floating = ty == Type::F64;
                let (ins, llvm_ty) = match op {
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
                    BinaryOp::Add => ("add", super::llty(&ty)),
                    BinaryOp::Sub => ("sub", super::llty(&ty)),
                    BinaryOp::Mul => ("mul", super::llty(&ty)),
                    BinaryOp::Div => ("sdiv", super::llty(&ty)),
                    BinaryOp::Mod => ("srem", super::llty(&ty)),
                    BinaryOp::Eq => ("icmp eq", super::llty(&ty)),
                    BinaryOp::Ne => ("icmp ne", super::llty(&ty)),
                    BinaryOp::Lt => ("icmp slt", super::llty(&ty)),
                    BinaryOp::Le => ("icmp sle", super::llty(&ty)),
                    BinaryOp::Gt => ("icmp sgt", super::llty(&ty)),
                    BinaryOp::Ge => ("icmp sge", super::llty(&ty)),
                    BinaryOp::And => ("and", "i1"),
                    BinaryOp::Or => ("or", "i1"),
                };
                self.out
                    .push_str(&format!("  {result} = {ins} {llvm_ty} {a}, {b}\n"));
                (result, e.ty.clone())
            }
        })
    }
}
pub(super) fn generate(ir: &IrModule) -> Result<String, Diagnostic> {
    super::hir::verify(&ir.hir)?;
    let entry = ir
        .hir
        .functions
        .iter()
        .find(|f| f.name == "utama")
        .ok_or_else(|| {
            diag(
                "VUE-SEM-002",
                "fungsi entry point 'utama' tidak ditemukan",
                Default::default(),
            )
        })?;
    if !entry.params.is_empty() || entry.result != Type::Void {
        return Err(diag(
            "VUE-SEM-003",
            "entry point harus utama() hasil void",
            entry.span,
        ));
    }
    HirGenerator::new(&ir.hir).module(&ir.hir)
}
