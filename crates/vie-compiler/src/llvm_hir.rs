//! LLVM IR generation langsung dari HIR tervalidasi.
use crate::{
    Diagnostic, HirBlock, HirExpr, HirExprKind, HirFunction, HirModule, HirStmt, HirStmtKind,
    IrModule, Signature, Type, diag,
};
use std::collections::HashMap;
use vie_syntax::{BinaryOp, StructDecl, UnaryOp};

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
    structs: Vec<StructDecl>,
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
            structs: m.structs.clone(),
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
        for structure in &m.structs {
            let fields = structure
                .fields
                .iter()
                .map(|field| super::llty(&field.ty))
                .collect::<Vec<_>>()
                .join(", ");
            self.out.push_str(&format!(
                "{} = type {{ {fields} }}\n",
                super::llty(&Type::Struct(structure.name.clone()))
            ));
        }
        if !m.structs.is_empty() {
            self.out.push('\n');
        }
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
        let (uses_builtins, uses_argv) = super::hir_uses_runtime_builtins(m);
        if uses_builtins {
            output.push_str(super::RUNTIME_PREAMBLE);
        }
        if uses_argv {
            output.push_str("\ndefine i32 @main(i32 %argc, ptr %argv) {\nentry:\n  store i32 %argc, ptr @vie_argc\n  store ptr %argv, ptr @vie_argv\n  call void @vie_utama()\n  ret i32 0\n}\n");
        } else {
            output.push_str(
                "\ndefine i32 @main() {\nentry:\n  call void @vie_utama()\n  ret i32 0\n}\n",
            );
        }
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
                if let HirExprKind::Borrow {
                    mutable,
                    value: place,
                } = &value.kind
                {
                    let (ptr, ty) = self.projected_address(place, env)?;
                    if let Type::Reference { kind, referent, .. } = &binding.ty {
                        if **referent != ty
                            || (*kind == vie_syntax::ReferenceKind::Exclusive) != *mutable
                        {
                            return Err(diag(
                                "VUE-CG-021",
                                "tipe reference borrower tidak cocok dengan place",
                                value.span,
                            ));
                        }
                        let slot = self.id();
                        self.out.push_str(&format!(
                            "  {slot} = alloca ptr\n  store ptr {ptr}, ptr {slot}\n"
                        ));
                        env.insert(
                            binding.id,
                            Storage {
                                ty: binding.ty.clone(),
                                ptr: slot,
                                mutable: binding.mutable,
                            },
                        );
                        return Ok(());
                    }
                    if ty != binding.ty {
                        return Err(diag(
                            "VUE-CG-021",
                            "tipe borrower tidak cocok dengan place yang dipinjam",
                            value.span,
                        ));
                    }
                    env.insert(
                        binding.id,
                        Storage {
                            ty,
                            ptr,
                            // Hak akses berasal dari jenis pinjaman; binding lokal
                            // tidak mengubah shared borrow menjadi writable.
                            mutable: *mutable,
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
                if !slot.mutable
                    && !matches!(
                        slot.ty,
                        Type::Reference {
                            kind: vie_syntax::ReferenceKind::Exclusive,
                            ..
                        }
                    )
                {
                    return Err(diag(
                        "VUE-CG-002",
                        "assignment ke binding immutable lolos sampai codegen HIR",
                        s.span,
                    ));
                }
                if let Type::Reference {
                    kind: vie_syntax::ReferenceKind::Exclusive,
                    referent,
                    ..
                } = &slot.ty
                {
                    if **referent != observed_type {
                        return Err(diag(
                            "VUE-CG-003",
                            "tipe write melalui reference berbeda dari referent",
                            s.span,
                        ));
                    }
                    let address = self.id();
                    self.out.push_str(&format!(
                        "  {address} = load ptr, ptr {}\n  store {} {result}, ptr {address}\n",
                        slot.ptr,
                        super::llty(referent)
                    ));
                    return Ok(());
                }
                if matches!(
                    slot.ty,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    }
                ) {
                    return Err(diag(
                        "VUE-REF-011",
                        "write melalui shared reference ditolak codegen HIR",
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
            HirStmtKind::AssignField {
                target,
                fields,
                value,
            } => {
                let slot = env.get(target).cloned().ok_or_else(|| {
                    diag("VUE-CG-023", "target field binding tidak ditemukan", s.span)
                })?;
                if !slot.mutable {
                    return Err(diag(
                        "VUE-CG-002",
                        "field pada binding immutable tidak dapat diubah",
                        s.span,
                    ));
                }
                let mut leaf_ty = slot.ty.clone();
                for index in fields {
                    leaf_ty = self.field_type(&leaf_ty, *index)?;
                }
                let (rhs, rhs_ty) = if matches!(
                    (&leaf_ty, &value.kind),
                    (Type::Reference { .. }, HirExprKind::Borrow { .. })
                ) {
                    let HirExprKind::Borrow { value: owner, .. } = &value.kind else {
                        unreachable!()
                    };
                    let (address, owner_ty) = self.projected_address(owner, env)?;
                    let Type::Reference { referent, .. } = &leaf_ty else {
                        unreachable!()
                    };
                    if owner_ty != **referent {
                        return Err(diag(
                            "VUE-CG-031",
                            "owner tidak cocok dengan referent field reference",
                            value.span,
                        ));
                    }
                    (address, value.ty.clone())
                } else {
                    self.expr(value, env)?
                };
                let replaces_reference = match (&leaf_ty, &rhs_ty) {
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
                if let Type::Reference {
                    kind: vie_syntax::ReferenceKind::Exclusive,
                    referent,
                    ..
                } = &leaf_ty
                    && !replaces_reference
                {
                    if **referent != rhs_ty
                        && !(**referent == Type::I64 && matches!(value.kind, HirExprKind::Int(_)))
                    {
                        return Err(diag(
                            "VUE-CG-003",
                            "nilai tidak sesuai referent reference field",
                            s.span,
                        ));
                    }
                    let mut pointer = slot.ptr.clone();
                    let mut current_ty = slot.ty.clone();
                    for index in fields {
                        let address = self.id();
                        self.out.push_str(&format!("  {address} = getelementptr inbounds {}, ptr {pointer}, i32 0, i32 {index}\n", super::llty(&current_ty)));
                        pointer = address;
                        current_ty = self.field_type(&current_ty, *index)?;
                    }
                    let address = self.id();
                    self.out.push_str(&format!(
                        "  {address} = load ptr, ptr {pointer}\n  store {} {rhs}, ptr {address}\n",
                        super::llty(referent)
                    ));
                    return Ok(());
                }
                if matches!(
                    leaf_ty,
                    Type::Reference {
                        kind: vie_syntax::ReferenceKind::Shared,
                        ..
                    }
                ) && !replaces_reference
                {
                    return Err(diag(
                        "VUE-REF-011",
                        "write melalui shared reference field ditolak codegen HIR",
                        s.span,
                    ));
                }
                let old = self.id();
                self.out.push_str(&format!(
                    "  {old} = load {}, ptr {}\n",
                    super::llty(&slot.ty),
                    slot.ptr
                ));
                let (updated, leaf_ty) = self.update_aggregate(&slot.ty, &old, fields, &rhs)?;
                if leaf_ty != rhs_ty
                    && !crate::reference::parameter_compatible(&leaf_ty, &rhs_ty)
                    && !(leaf_ty == Type::I64 && matches!(value.kind, HirExprKind::Int(_)))
                {
                    return Err(diag(
                        "VUE-CG-003",
                        "tipe nilai tidak sesuai tipe field",
                        s.span,
                    ));
                }
                self.out.push_str(&format!(
                    "  store {} {updated}, ptr {}\n",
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
    fn projected_address(
        &mut self,
        expr: &HirExpr,
        env: &HashMap<u32, Storage>,
    ) -> Result<(String, Type), Diagnostic> {
        match &expr.kind {
            HirExprKind::Local(id) => {
                let storage = env.get(id).ok_or_else(|| {
                    diag(
                        "VUE-CG-022",
                        "binding pemilik peminjaman tidak ditemukan backend",
                        expr.span,
                    )
                })?;
                Ok((storage.ptr.clone(), storage.ty.clone()))
            }
            HirExprKind::Field { value, index } => {
                let (parent_ptr, parent_ty) = self.projected_address(value, env)?;
                let field_ty = self.field_type(&parent_ty, *index)?;
                let address = self.id();
                self.out.push_str(&format!(
                    "  {address} = getelementptr inbounds {}, ptr {parent_ptr}, i32 0, i32 {index}\n",
                    super::llty(&parent_ty)
                ));
                Ok((address, field_ty))
            }
            HirExprKind::Deref(reference) => {
                let (pointer, reference_ty) = self.expr(reference, env)?;
                let Type::Reference { referent, .. } = reference_ty else {
                    return Err(diag(
                        "VUE-CG-021",
                        "reborrow dereference memerlukan reference yang terverifikasi",
                        expr.span,
                    ));
                };
                Ok((pointer, *referent))
            }
            _ => Err(diag(
                "VUE-CG-021",
                "borrow HIR hanya mendukung binding, field, atau dereference reference",
                expr.span,
            )),
        }
    }

    fn field_type(&self, ty: &Type, index: u32) -> Result<Type, Diagnostic> {
        let Type::Struct(name) = ty else {
            return Err(diag(
                "VUE-CG-030",
                "proyeksi LLVM field melewati tipe non-struktur",
                Default::default(),
            ));
        };
        self.structs
            .iter()
            .find(|d| d.name == *name)
            .and_then(|d| d.fields.get(index as usize))
            .map(|f| f.ty.clone())
            .ok_or_else(|| {
                diag(
                    "VUE-CG-031",
                    format!("field {index} tidak ada pada struktur '{name}'"),
                    Default::default(),
                )
            })
    }
    fn update_aggregate(
        &mut self,
        ty: &Type,
        old: &str,
        path: &[u32],
        rhs: &str,
    ) -> Result<(String, Type), Diagnostic> {
        let Some((&index, rest)) = path.split_first() else {
            return Err(diag(
                "VUE-CG-032",
                "field assignment tanpa proyeksi",
                Default::default(),
            ));
        };
        let field_ty = self.field_type(ty, index)?;
        let inserted = if rest.is_empty() {
            let value = self.id();
            self.out.push_str(&format!(
                "  {value} = insertvalue {} {old}, {} {rhs}, {index}\n",
                super::llty(ty),
                super::llty(&field_ty)
            ));
            value
        } else {
            let child = self.id();
            self.out.push_str(&format!(
                "  {child} = extractvalue {} {old}, {index}\n",
                super::llty(ty)
            ));
            let (updated_child, leaf_ty) = self.update_aggregate(&field_ty, &child, rest, rhs)?;
            let value = self.id();
            self.out.push_str(&format!(
                "  {value} = insertvalue {} {old}, {} {updated_child}, {index}\n",
                super::llty(ty),
                super::llty(&field_ty)
            ));
            return Ok((value, leaf_ty));
        };
        Ok((inserted, field_ty))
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
            HirExprKind::Construct { name, fields } => {
                let ty = Type::Struct(name.clone());
                let mut aggregate = "zeroinitializer".to_owned();
                // Field expressions dievaluasi dalam urutan source, tetapi tiap nilai
                // dimasukkan ke slot layout berdasarkan indeks deklarasi field.
                for (index, value) in fields {
                    let field_ty = self.field_type(&ty, *index)?;
                    let (field_value, _) = if let (
                        Type::Reference { referent, .. },
                        HirExprKind::Borrow { value: owner, .. },
                    ) = (&field_ty, &value.kind)
                    {
                        let (address, owner_ty) = self.projected_address(owner, env)?;
                        if owner_ty != **referent {
                            return Err(diag(
                                "VUE-CG-031",
                                "owner tidak cocok dengan referent field reference",
                                value.span,
                            ));
                        }
                        (address, field_ty.clone())
                    } else {
                        self.expr(value, env)?
                    };
                    let next = self.id();
                    self.out.push_str(&format!(
                        "  {next} = insertvalue {} {aggregate}, {} {field_value}, {index}\n",
                        super::llty(&ty),
                        super::llty(&field_ty)
                    ));
                    aggregate = next;
                }
                (aggregate, ty)
            }
            HirExprKind::Deref(reference) => {
                let (pointer, reference_ty) = self.expr(reference, env)?;
                let Type::Reference { referent, .. } = reference_ty else {
                    return Err(diag(
                        "VUE-REF-009",
                        "dereference memerlukan reference",
                        reference.span,
                    ));
                };
                let loaded = self.id();
                self.out.push_str(&format!(
                    "  {loaded} = load {}, ptr {pointer}\n",
                    super::llty(&referent)
                ));
                (loaded, *referent)
            }
            HirExprKind::Field { value, index } => {
                let (aggregate, ty) = self.expr(value, env)?;
                let result = self.id();
                let field_ty = self.field_type(&ty, *index)?;
                self.out.push_str(&format!(
                    "  {result} = extractvalue {} {aggregate}, {index}\n",
                    super::llty(&ty)
                ));
                (result, field_ty)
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
                let sig = self
                    .signatures
                    .get(name)
                    .cloned()
                    .or_else(|| super::builtin_signature(name))
                    .ok_or_else(|| {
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
                    UnaryOp::Deref => {
                        return Err(diag(
                            "VUE-REF-013",
                            "deref harus diturunkan ke node HIR bertipe",
                            e.span,
                        ));
                    }
                }
                (result, e.ty.clone())
            }
            HirExprKind::Binary { op, left, right } => {
                let (a, ty) = self.expr(left, env)?;
                let (b, _) = self.expr(right, env)?;
                let result = self.id();
                let floating = ty == Type::F64;
                let (ins, llvm_ty): (&str, String) = match op {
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
                    BinaryOp::And => ("and", "i1".to_owned()),
                    BinaryOp::Or => ("or", "i1".to_owned()),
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
    crate::perify::analyze_hir_program(&ir.hir.functions, &ir.hir.structs)?;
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
