use std::process::Command;
use vie_compiler::{build_native, compile, llvm_ir};

#[test]
fn strict_hir_compiles_native_without_ast_analysis_path() {
    let source = "fungsi utama() hasil void { vout(40 + 2) }";
    let program = vie_syntax::parse(source).expect("frontend parse");
    let module = compile(&program).expect("strict HIR semantic and Perify path");
    assert!(
        module.functions.is_empty(),
        "strict output has no AST adapter"
    );
    let llvm = llvm_ir(&module).expect("HIR LLVM generation");
    assert!(llvm.contains("define void @vie_utama()"));
    assert!(
        llvm.contains("i32 42"),
        "HIR constant folding must run in strict mode"
    );
    let output = std::env::temp_dir().join(format!("vie-hir-strict-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"42\n");
}

#[test]
fn strict_hir_compiles_nested_structs_and_field_updates_natively() {
    let source = r#"
struktur Posisi {
    x: i32,
    y: i64,
}

struktur Objek {
    posisi: Posisi,
    nilai: i32,
}

fungsi buat_objek(x: i32, y: i64) hasil Objek {
    kembalikan Objek {
        posisi: Posisi { x: x, y: y },
        nilai: 7,
    }
}

fungsi utama() hasil void {
    ubah objek: Objek = buat_objek(3, 9)
    vout(objek.posisi.x)
    objek.posisi.x = 42
    objek.nilai = objek.posisi.x
    vout(objek.posisi.x)
    vout(objek.posisi.y)
    vout(objek.nilai)
}
"#;
    let program = vie_syntax::parse(source).expect("nested struct frontend parse");
    let module = compile(&program).expect("strict HIR lowering and verification");
    assert!(
        module.functions.is_empty(),
        "strict mode has no AST adapter"
    );

    let output = std::env::temp_dir().join(format!("vie-hir-nested-struct-{}", std::process::id()));
    build_native(&module, &output).expect("nested struct native build");
    let run = Command::new(&output)
        .output()
        .expect("nested struct native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"3\n42\n9\n42\n");
}

#[test]
fn strict_hir_rejects_borrow_after_owner_move() {
    let source = r#"
fungsi utama() hasil void {
    ubah owner = 7
    buat relocated = vlih owner
    buat borrower = vpin owner
    vout(borrower)
}
"#;
    let program = vie_syntax::parse(source).expect("frontend parse");
    let error = compile(&program).expect_err("HIR Perify must reject use after move");
    assert_eq!(error.kode, "VUE-PERIFY-001");
}

#[test]
fn strict_hir_rejects_void_parameters_and_verifier_rechecks_hir() {
    let invalid =
        vie_syntax::parse("fungsi terima(nilai: void) hasil void {} fungsi utama() hasil void {}")
            .expect("void parameter syntax parses so semantic validation owns the diagnostic");
    let error = compile(&invalid).expect_err("void parameters must be rejected");
    assert_eq!(error.kode, "VUE-TYPE-021");

    let valid =
        vie_syntax::parse("fungsi terima(nilai: i32) hasil void {} fungsi utama() hasil void {}")
            .expect("valid parameter syntax");
    let mut module = compile(&valid).expect("valid HIR module");
    module.hir.functions[0].params[0].ty = vie_syntax::Type::Void;
    let error = vie_compiler::hir::verify(&module.hir)
        .expect_err("public HIR verifier must reject a forged void parameter");
    assert_eq!(error.kode, "VUE-TYPE-021");
}

#[test]
fn strict_hir_verifier_rejects_duplicate_struct_field_indexes() {
    let source = r#"
struktur Titik { x: i32, y: i32 }
fungsi utama() hasil void {
    buat titik: Titik = Titik { x: 1, y: 2 }
}
"#;
    let program = vie_syntax::parse(source).expect("valid Struct initializer parse");
    let mut module = compile(&program).expect("valid Struct HIR");
    let vie_compiler::HirStmtKind::Let { value, .. } =
        &mut module.hir.functions[0].body.statements[0].kind
    else {
        panic!("expected Struct local binding");
    };
    let vie_compiler::HirExprKind::Construct { fields, .. } = &mut value.kind else {
        panic!("expected Struct constructor expression");
    };
    let first_index = fields[0].0;
    fields[1].0 = first_index;

    let error = vie_compiler::hir::verify(&module.hir)
        .expect_err("HIR verifier must reject duplicate field layout indexes");
    assert_eq!(error.kode, "VUE-HIR-050");
}

#[test]
fn strict_hir_rejects_void_local_bindings() {
    let program = vie_syntax::parse("fungsi utama() hasil void { buat kosong = pastikan(benar) }")
        .expect("void expression binding parses before semantic validation");
    let error = compile(&program).expect_err("void cannot be stored in a local binding");
    assert_eq!(error.kode, "VUE-HIR-052");
}

#[test]
fn strict_hir_requires_entry_point() {
    let source = "fungsi nilai() hasil i32 { kembalikan 1 }";
    let program = vie_syntax::parse(source).expect("frontend parse");
    let error = compile(&program).expect_err("strict production requires utama");
    assert_eq!(error.kode, "VUE-SEM-002");
}

#[test]
fn strict_hir_prints_unicode_characters_as_utf8() {
    let source = "fungsi echo(c: karakter) hasil karakter { kembalikan c } fungsi utama() hasil void { vout(echo('é')); vout(echo('界')); vout(echo('🙂')) }";
    let program = vie_syntax::parse(source).expect("character parser");
    let module = compile(&program).expect("HIR character pipeline");
    let output = std::env::temp_dir().join(format!("vie-hir-char-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR character build");
    let run = Command::new(&output)
        .output()
        .expect("run HIR char program");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, "é\n界\n🙂\n".as_bytes());
}

#[test]
fn strict_hir_assertion_traps_on_a_false_condition() {
    let program = vie_syntax::parse("fungsi utama() hasil void { pastikan(1 == 2) }").unwrap();
    let module = compile(&program).expect("assertion type-checks; condition is runtime data");
    let output = std::env::temp_dir().join(format!("vie-hir-assert-{}", std::process::id()));
    build_native(&module, &output).expect("native assertion build");
    let run = Command::new(&output)
        .output()
        .expect("run assertion program");
    let _ = std::fs::remove_file(&output);
    assert!(!run.status.success());
}

#[test]
fn strict_hir_supports_out_of_order_named_struct_initializers() {
    let source = r#"
struktur Catatan {
    pertama: i32,
    kedua: i32,
    ketiga: i32,
}

fungsi catat(nilai: i32) hasil i32 {
    vout(nilai)
    kembalikan nilai
}

fungsi utama() hasil void {
    ubah data: Catatan = Catatan {
        ketiga: catat(30),
        pertama: catat(10),
        kedua: catat(20),
    }
    vout(data.pertama)
    vout(data.kedua)
    vout(data.ketiga)
}
"#;
    let program = vie_syntax::parse(source).expect("named struct initializer parse");
    let module =
        compile(&program).expect("HIR preserves source evaluation order and declaration layout");
    let output = std::env::temp_dir().join(format!("vie-hir-named-struct-{}", std::process::id()));
    build_native(&module, &output).expect("named struct native build");
    let run = Command::new(&output)
        .output()
        .expect("named struct native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"30\n10\n20\n10\n20\n30\n");
}

#[test]
fn strict_hir_rejects_mutation_of_immutable_struct_binding() {
    let source = r#"
struktur Titik { x: i32 }
fungsi utama() hasil void {
    buat titik: Titik = Titik { x: 1 }
    titik.x = 2
}
"#;
    let program = vie_syntax::parse(source).expect("immutable field parse");
    let error = compile(&program).expect_err("immutable struct binding cannot be mutated");
    assert_eq!(error.kode, "VUE-HIR-009");
}

#[test]
fn strict_hir_rejects_unknown_struct_field_assignment() {
    let source = r#"
struktur Titik { x: i32 }
fungsi utama() hasil void {
    ubah titik: Titik = Titik { x: 1 }
    titik.tidak_ada = 2
}
"#;
    let program = vie_syntax::parse(source).expect("unknown field parse");
    let error = compile(&program).expect_err("unknown field must not reach LLVM");
    assert_eq!(error.kode, "VUE-HIR-044");
}

#[test]
fn strict_hir_rejects_struct_field_assignment_type_mismatch() {
    let source = r#"
struktur Titik { x: i32 }
fungsi utama() hasil void {
    ubah titik: Titik = Titik { x: 1 }
    titik.x = benar
}
"#;
    let program = vie_syntax::parse(source).expect("field type mismatch parse");
    let error = compile(&program).expect_err("field assignment type must match declaration");
    assert_eq!(error.kode, "VUE-HIR-045");
}

#[test]
fn strict_hir_rejects_field_mutation_conflicting_with_shared_owner_borrow() {
    let source = r#"
struktur Titik { x: i32, y: i32 }
fungsi utama() hasil void {
    ubah titik: Titik = Titik { x: 1, y: 2 }
    buat pin = vpin titik
    titik.x = 3
    vout(pin.x)
}
"#;
    let program = vie_syntax::parse(source).expect("borrow conflict source parse");
    let error = compile(&program).expect_err("field write conflicts with shared root borrow");
    assert_eq!(error.kode, "VUE-LOAN-015");
}

#[test]
fn strict_hir_supports_partial_field_move_sibling_access_and_reinitialization() {
    let source = r#"
struktur Titik { x: i32, y: i32 }
struktur Paket { titik: Titik, kode: i32 }
fungsi total(nilai: Paket) hasil i32 {
    kembalikan nilai.titik.x + nilai.titik.y + nilai.kode
}
fungsi utama() hasil void {
    ubah paket: Paket = Paket { titik: Titik { x: 1, y: 2 }, kode: 7 }
    buat x = vlih paket.titik.x
    vout(x)
    vout(paket.titik.y)
    paket.titik.x = 9
    vout(paket.titik.x)
    vout(paket.kode)
    vout(total(paket))
}
"#;
    let program = vie_syntax::parse(source).expect("nested partial field move source parses");
    let module = compile(&program).expect("HIR supports sibling field access and reinitialization");
    assert!(
        module.functions.is_empty(),
        "strict mode must remain HIR-only"
    );
    let output = std::env::temp_dir().join(format!("vie-hir-partial-move-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR build");
    let run = Command::new(&output)
        .output()
        .expect("native HIR execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"1\n2\n9\n7\n18\n");
}

#[test]
fn strict_hir_rejects_read_of_the_moved_field_before_reinitialization() {
    let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    ubah pasangan: Pasangan = Pasangan { kiri: 1, kanan: 2 }
    buat kiri = vlih pasangan.kiri
    vout(pasangan.kiri)
}
"#;
    let program = vie_syntax::parse(source).expect("moved field source parses");
    let error = compile(&program).expect_err("the exact moved field cannot be read again");
    assert_eq!(error.kode, "VUE-PERIFY-005");
}

#[test]
fn strict_hir_rejects_read_of_aggregate_after_partial_field_move() {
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
    let program = vie_syntax::parse(source).expect("partial aggregate read source parses");
    let error = compile(&program).expect_err("aggregate read must reject partially moved Struct");
    assert_eq!(error.kode, "VUE-PERIFY-005");
}

#[test]
fn strict_hir_passes_and_returns_nested_structs_by_value() {
    let source = r#"
struktur Titik {
    x: i32,
    y: i64,
}
struktur Paket {
    titik: Titik,
    kode: i32,
}

fungsi ubah_paket(mutasi: Paket) hasil Paket {
    mutasi.titik.x = mutasi.titik.x + 2
    mutasi.kode = mutasi.kode + 1
    kembalikan mutasi
}

fungsi buat_paket() hasil Paket {
    kembalikan Paket {
        kode: 7,
        titik: Titik { y: 9000000000, x: 40 },
    }
}

fungsi utama() hasil void {
    buat awal: Paket = buat_paket()
    buat akhir: Paket = ubah_paket(awal)
    vout(akhir.titik.x)
    vout(akhir.titik.y)
    vout(akhir.kode)
}
"#;
    let program = vie_syntax::parse(source).expect("Struct ABI source parse");
    let module = compile(&program).expect("strict-HIR Struct parameter and result validation");
    assert!(
        module.functions.is_empty(),
        "strict-HIR must not expose AST functions"
    );

    let output =
        std::env::temp_dir().join(format!("vie-hir-struct-abi-strict-{}", std::process::id()));
    build_native(&module, &output).expect("strict-HIR Struct by-value ABI build");
    let run = Command::new(&output)
        .output()
        .expect("strict-HIR Struct by-value ABI execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"42\n9000000000\n8\n");
}

#[test]
fn strict_hir_rejects_wrong_struct_argument_and_return_types() {
    let wrong_argument = r#"
struktur Kiri { nilai: i32 }
struktur Kanan { nilai: i32 }
fungsi terima(data: Kiri) hasil void {}
fungsi utama() hasil void {
    buat kanan: Kanan = Kanan { nilai: 1 }
    terima(kanan)
}
"#;
    let program = vie_syntax::parse(wrong_argument).expect("wrong argument source parses");
    let error = compile(&program).expect_err("Struct argument type must match signature");
    assert_eq!(error.kode, "VUE-HIR-022");

    let wrong_return = r#"
struktur Kiri { nilai: i32 }
struktur Kanan { nilai: i32 }
fungsi kembalikan_data(data: Kiri) hasil Kanan {
    kembalikan data
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(wrong_return).expect("wrong return source parses");
    let error = compile(&program).expect_err("Struct return type must match signature");
    assert_eq!(error.kode, "VUE-HIR-011");
}

#[test]
fn strict_hir_perify_accepts_shared_borrows_of_sibling_fields() {
    let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    ubah data: Pasangan = Pasangan { kiri: 10, kanan: 20 }
    buat pin_kiri = vpin data.kiri
    buat pin_kanan = vpin data.kanan
    vout(pin_kiri)
    vout(pin_kanan)
}
"#;
    let program = vie_syntax::parse(source).expect("field borrow source parses");
    compile(&program).expect("strict HIR accepts disjoint shared field loans");
}

#[test]
fn strict_hir_perify_rejects_conflicting_borrow_of_same_field() {
    let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    ubah data: Pasangan = Pasangan { kiri: 10, kanan: 20 }
    buat pin = vpin data.kiri
    buat pin_lagi = vpinm data.kiri
    vout(pin)
    vout(pin_lagi)
}
"#;
    let program = vie_syntax::parse(source).expect("conflicting field borrow source parses");
    let error = compile(&program).expect_err("strict HIR detects same-field overlap");
    assert_eq!(error.kode, "VUE-LOAN-010");
}

#[test]
fn strict_hir_perify_rejects_exclusive_borrow_of_immutable_field_owner() {
    let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    buat data: Pasangan = Pasangan { kiri: 10, kanan: 20 }
    buat pin = vpinm data.kiri
    vout(pin)
}
"#;
    let program = vie_syntax::parse(source).expect("immutable field borrow source parses");
    let error = compile(&program).expect_err("strict HIR requires mutable root");
    assert_eq!(error.kode, "VUE-LOAN-017");
}

#[test]
fn strict_hir_native_exclusive_field_borrow_aliases_nested_owner_storage() {
    let source = r#"
struktur Titik { x: i32, y: i32 }
struktur Data { titik: Titik, lainnya: i32 }
fungsi utama() hasil void {
    ubah data: Data = Data { titik: Titik { x: 41, y: 7 }, lainnya: 9 }
    ubah pin_x = vpinm data.titik.x
    vout(pin_x)
    pin_x = pin_x + 1
    vakh pin_x
    vout(data.titik.x)
}
"#;
    let program = vie_syntax::parse(source).expect("nested field borrow parses");
    let module = compile(&program).expect("strict HIR accepts field loan");
    assert!(
        module.functions.is_empty(),
        "strict output must remain HIR-only"
    );
    let output = std::env::temp_dir().join(format!("vie-hir-field-alias-{}", std::process::id()));
    build_native(&module, &output).expect("strict HIR native field borrow build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n42\n");
}

#[test]
fn strict_hir_native_shared_field_reborrow_reads_the_same_owner_location() {
    let source = r#"
struktur Data { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    ubah data: Data = Data { kiri: 17, kanan: 23 }
    buat parent = vpin data.kiri
    buat child = vpin parent
    vout(child)
    vakh child
    vakh parent
    vout(data.kiri)
}
"#;
    let program = vie_syntax::parse(source).expect("shared field reborrow parses");
    let module = compile(&program).expect("strict HIR accepts shared reborrow");
    let output =
        std::env::temp_dir().join(format!("vie-hir-shared-reborrow-{}", std::process::id()));
    build_native(&module, &output).expect("strict native shared reborrow build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"17\n17\n");
}

#[test]
fn strict_hir_native_nested_reborrow_restores_exclusive_parent_alias() {
    let source = r#"
struktur Titik { x: i32, y: i32 }
struktur Data { titik: Titik }
fungsi utama() hasil void {
    ubah data: Data = Data { titik: Titik { x: 41, y: 7 } }
    ubah parent = vpinm data
    ubah child = vpinm parent.titik.x
    buat grandchild = vpin child
    vout(grandchild)
    vakh grandchild
    child = child + 1
    vakh child
    parent.titik.x = parent.titik.x + 1
    vakh parent
    vout(data.titik.x)
}
"#;
    let program = vie_syntax::parse(source).expect("nested reborrow parses");
    let module = compile(&program).expect("strict HIR accepts nested reborrow");
    let output =
        std::env::temp_dir().join(format!("vie-hir-nested-reborrow-{}", std::process::id()));
    build_native(&module, &output).expect("strict native nested reborrow build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n43\n");
}

#[test]
fn strict_hir_native_exclusive_borrow_uses_nonzero_sibling_field_offset() {
    let source = r#"
struktur Pair { left: i32, right: i32 }
fungsi utama() hasil void {
    ubah data: Pair = Pair { left: 5, right: 19 }
    ubah pin = vpinm data.right
    pin = pin + 3
    vakh pin
    vout(data.left)
    vout(data.right)
}
"#;
    let program = vie_syntax::parse(source).expect("nonzero field borrow parses");
    let module = compile(&program).expect("strict HIR Perify accepts field");
    let output = std::env::temp_dir().join(format!("vie-hir-nonzero-field-{}", std::process::id()));
    build_native(&module, &output).expect("strict HIR native build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"5\n22\n");
}

#[test]
fn strict_hir_native_exclusive_sibling_field_borrows_alias_disjoint_locations() {
    let source = r#"
struktur Pair { left: i32, right: i32 }
fungsi utama() hasil void {
    ubah data: Pair = Pair { left: 5, right: 19 }
    ubah left = vpinm data.left
    ubah right = vpinm data.right
    left = left + 1
    right = right + 3
    vakh right
    vakh left
    vout(data.left)
    vout(data.right)
}
"#;
    let program = vie_syntax::parse(source).expect("exclusive sibling field loans parse");
    let module = compile(&program).expect("strict HIR accepts disjoint exclusive loans");
    let output =
        std::env::temp_dir().join(format!("vie-hir-exclusive-siblings-{}", std::process::id()));
    build_native(&module, &output).expect("native build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"6\n22\n");
}

#[test]
fn strict_hir_field_loan_branch_and_loop_matrix() {
    let cases = [
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } ubah flag = benar jika flag { buat pin = vpin data.left vout(pin) } jika tidak {} data.left = 3 }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } jika benar { buat a = vpin data.left vout(a) } jika tidak { buat b = vpin data.right vout(b) } data.left = 3 }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } buat pin = vpin data.left ubah flag = benar jika flag { vakh pin } jika tidak {} data.left = 3 }"#,
            false,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } jika benar { jika salah { buat a = vpin data.left vout(a) } jika tidak { buat b = vpin data.right vout(b) } } data.left = 3 }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } ubah flag = salah selama flag { buat pin = vpin data.left vout(pin) hentikan } data.left = 3 }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } ubah parent = vpinm data.left ubah flag = salah selama flag { buat child = vpin parent vout(child) lanjutkan } parent = 4 vakh parent vout(data.left) }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } ubah flag = benar selama flag { buat pin = vpin data.left hentikan } data.left = 3 }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } ubah flag = benar selama flag { buat pin = vpin data.left lanjutkan } data.left = 3 }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi ambil() hasil i32 { ubah data: Pair = Pair { left: 1, right: 2 } buat pin = vpin data.left kembalikan data.right } fungsi utama() hasil void { vout(ambil()) }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } buat pin = vpin data.left ubah flag = salah selama flag { vout(pin) hentikan } vakh pin vout(data.left) }"#,
            true,
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } buat pin = vpin data.left ubah flag = benar jika flag { buat moved = vlih data.left } jika tidak {} vout(pin) }"#,
            false,
        ),
    ];
    for (index, (source, expected)) in cases.into_iter().enumerate() {
        let program =
            vie_syntax::parse(source).unwrap_or_else(|error| panic!("case {index}: {error}"));
        assert_eq!(
            compile(&program).is_ok(),
            expected,
            "strict-HIR case {index}"
        );
    }
}

#[test]
fn strict_hir_native_nested_nonzero_field_projection_aliases_correct_location() {
    let source = r#"
struktur Point { x: i32, y: i32 }
struktur Boxed { point: Point, tail: i32 }
fungsi utama() hasil void {
    ubah data: Boxed = Boxed { point: Point { x: 3, y: 17 }, tail: 99 }
    ubah pin = vpinm data.point.y
    pin = pin + 5
    vakh pin
    vout(data.point.x)
    vout(data.point.y)
    vout(data.tail)
}
"#;
    let program = vie_syntax::parse(source).expect("nested nonzero projection parses");
    let module = compile(&program).expect("strict HIR nested projection loan accepted");
    let output = std::env::temp_dir().join(format!("vie-hir-nested-offset-{}", std::process::id()));
    build_native(&module, &output).expect("strict HIR native build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"3\n22\n99\n");
}

#[test]
fn strict_hir_field_borrow_rejects_moved_or_conflicting_field_access() {
    for (source, expected) in [
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } buat moved = vlih data.left buat pin = vpin data.left vout(pin) }"#,
            "VUE-PERIFY-005",
        ),
        (
            r#"struktur Pair { left: i32, right: i32 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 } buat pin = vpin data.left data.left = 3 vout(pin) }"#,
            "VUE-LOAN-015",
        ),
    ] {
        let program = vie_syntax::parse(source).expect("field access source parses");
        let error = compile(&program).expect_err("overlapping or moved field rejected");
        assert_eq!(error.kode, expected);
    }
}

fn promote_local_borrow_to_hir_reference(
    module: &mut vie_compiler::IrModule,
    name: &str,
    kind: vie_syntax::ReferenceKind,
) {
    use vie_compiler::{HirExpr, HirExprKind, HirStmtKind};
    use vie_syntax::{RegionId, Type};
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let (binding_id, referent, reference_type) = function
        .body
        .statements
        .iter_mut()
        .find_map(|stmt| {
            let HirStmtKind::Let { binding, value } = &mut stmt.kind else {
                return None;
            };
            if binding.name != name {
                return None;
            }
            let HirExprKind::Borrow { value: origin, .. } = &value.kind else {
                return None;
            };
            let loan_id = binding.loan_id?;
            let referent = origin.ty.clone();
            let reference = Type::Reference {
                kind,
                referent: Box::new(referent.clone()),
                region: RegionId(loan_id),
            };
            binding.ty = reference.clone();
            value.ty = reference.clone();
            Some((binding.id, referent, reference))
        })
        .expect("borrow binding to promote");
    fn wrap_print(
        block: &mut vie_compiler::HirBlock,
        binding_id: u32,
        referent: &Type,
        reference_type: &Type,
    ) -> bool {
        for statement in &mut block.statements {
            match &mut statement.kind {
                HirStmtKind::Print(expr) | HirStmtKind::PrintErr(expr) => {
                    if matches!(expr.kind, HirExprKind::Local(id) if id == binding_id) {
                        let mut local = expr.clone();
                        local.ty = reference_type.clone();
                        *expr = HirExpr {
                            id: u32::MAX,
                            ty: referent.clone(),
                            span: local.span,
                            kind: HirExprKind::Deref(Box::new(local)),
                        };
                        return true;
                    }
                }
                HirStmtKind::If { yes, no, .. } => {
                    if wrap_print(yes, binding_id, referent, reference_type)
                        || wrap_print(no, binding_id, referent, reference_type)
                    {
                        return true;
                    }
                }
                HirStmtKind::Loop { body, .. } => {
                    if wrap_print(body, binding_id, referent, reference_type) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }
    assert!(
        wrap_print(&mut function.body, binding_id, &referent, &reference_type),
        "borrower read to dereference"
    );
}

#[test]
fn strict_hir_native_shared_reference_dereference_reads_the_origin() {
    let source = "fungsi utama() hasil void { ubah x = 41; buat r = vpin x; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    vie_compiler::hir::verify(&module.hir).expect("well-formed local shared reference HIR");
    let output = std::env::temp_dir().join(format!("vie-hir-ref-shared-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR reference build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n");
}

#[test]
fn strict_hir_native_exclusive_reference_reads_writes_and_restores_owner() {
    let source = "fungsi utama() hasil void { ubah x = 41; ubah r = vpinm x; vout(r); r = 42; vakh r; vout(x) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Exclusive);
    vie_compiler::hir::verify(&module.hir).expect("well-formed local exclusive reference HIR");
    let output = std::env::temp_dir().join(format!("vie-hir-ref-exclusive-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR reference build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n42\n");
}

#[test]
fn strict_hir_verifier_rejects_reference_with_wrong_region_identity() {
    let source = "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let vie_compiler::HirStmtKind::Let { binding, value } = &mut function.body.statements[1].kind
    else {
        panic!("borrow let");
    };
    binding.ty = vie_syntax::Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(vie_syntax::Type::I32),
        region: vie_syntax::RegionId(999),
    };
    value.ty = binding.ty.clone();
    let error = vie_compiler::hir::verify(&module.hir).expect_err("forged region must be rejected");
    assert_eq!(error.kode, "VUE-REF-005");
}

#[test]
fn strict_hir_rejects_write_through_shared_reference() {
    use vie_compiler::{HirExpr, HirExprKind, HirStmt, HirStmtKind};
    let source = "fungsi utama() hasil void { ubah x = 1; ubah r = vpin x; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let target = match &function.body.statements[1].kind {
        HirStmtKind::Let { binding, .. } => binding.id,
        _ => panic!("borrow let"),
    };
    function.body.statements.insert(
        2,
        HirStmt {
            id: u32::MAX - 2,
            span: Default::default(),
            kind: HirStmtKind::Assign {
                target,
                value: HirExpr {
                    id: u32::MAX - 3,
                    ty: vie_syntax::Type::I32,
                    span: Default::default(),
                    kind: HirExprKind::Int(7),
                },
            },
        },
    );
    let error = vie_compiler::hir::verify(&module.hir).expect_err("shared reference is immutable");
    assert_eq!(error.kode, "VUE-REF-011");
}

#[test]
fn strict_hir_rejects_reference_construction_with_wrong_referent() {
    let source = "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let vie_compiler::HirStmtKind::Let { binding, value } = &mut function.body.statements[1].kind
    else {
        panic!("borrow let");
    };
    binding.ty = vie_syntax::Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(vie_syntax::Type::I64),
        region: vie_syntax::RegionId(binding.loan_id.unwrap()),
    };
    value.ty = binding.ty.clone();
    let error =
        vie_compiler::hir::verify(&module.hir).expect_err("referent must match the borrowed place");
    assert_eq!(error.kode, "VUE-REF-007");
}

#[test]
fn strict_hir_perify_rejects_dereference_after_explicit_loan_end() {
    let source = "fungsi utama() hasil void { ubah x = 41; buat r = vpin x; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let reference_id = match &function.body.statements[1].kind {
        vie_compiler::HirStmtKind::Let { binding, .. } => binding.id,
        _ => panic!("borrow let"),
    };
    function.body.statements.insert(
        2,
        vie_compiler::HirStmt {
            id: u32::MAX - 4,
            span: Default::default(),
            kind: vie_compiler::HirStmtKind::EndBorrow {
                binding: reference_id,
            },
        },
    );
    let error =
        vie_compiler::llvm_ir(&module).expect_err("Perify must reject reference use after vakh");
    assert!(
        error.kode.starts_with("VUE-LOAN-") || error.kode.starts_with("VUE-PERIFY-"),
        "{}",
        error.kode
    );
}

#[test]
fn strict_hir_rejects_exclusive_kind_mismatch_and_dereference_type_mismatch() {
    let source = "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let vie_compiler::HirStmtKind::Let { binding, value } = &mut function.body.statements[1].kind
    else {
        panic!("borrow let");
    };
    binding.ty = vie_syntax::Type::Reference {
        kind: vie_syntax::ReferenceKind::Exclusive,
        referent: Box::new(vie_syntax::Type::I32),
        region: vie_syntax::RegionId(binding.loan_id.unwrap()),
    };
    value.ty = binding.ty.clone();
    let error = vie_compiler::hir::verify(&module.hir).expect_err("kind must match borrow op");
    assert_eq!(error.kode, "VUE-REF-007");

    let mut mismatch_module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(
        &mut mismatch_module,
        "r",
        vie_syntax::ReferenceKind::Shared,
    );
    let function = mismatch_module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let vie_compiler::HirStmtKind::Print(value) = &mut function.body.statements[2].kind else {
        panic!("print");
    };
    value.ty = vie_syntax::Type::I64;
    let error = vie_compiler::hir::verify(&mismatch_module.hir)
        .expect_err("dereference result type must match referent");
    assert_eq!(error.kode, "VUE-REF-010");
}

#[test]
fn strict_hir_perify_rejects_owner_move_while_reference_is_active() {
    use vie_compiler::{HirBinding, HirExpr, HirExprKind, HirStmt, HirStmtKind};
    let source = "fungsi utama() hasil void { ubah owner = 41; buat r = vpin owner; vout(r) }";
    let program = vie_syntax::parse(source).unwrap();
    let mut module = compile(&program).unwrap();
    promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|f| f.name == "utama")
        .unwrap();
    let owner_id = match &function.body.statements[0].kind {
        HirStmtKind::Let { binding, .. } => binding.id,
        _ => panic!("owner let"),
    };
    function.body.statements.insert(
        2,
        HirStmt {
            id: u32::MAX - 5,
            span: Default::default(),
            kind: HirStmtKind::Let {
                binding: HirBinding {
                    id: u32::MAX - 6,
                    name: "relocated".into(),
                    ty: vie_syntax::Type::I32,
                    mutable: false,
                    loan_id: None,
                    span: Default::default(),
                },
                value: HirExpr {
                    id: u32::MAX - 7,
                    ty: vie_syntax::Type::I32,
                    span: Default::default(),
                    kind: HirExprKind::Move(Box::new(HirExpr {
                        id: u32::MAX - 8,
                        ty: vie_syntax::Type::I32,
                        span: Default::default(),
                        kind: HirExprKind::Local(owner_id),
                    })),
                },
            },
        },
    );
    let error = vie_compiler::llvm_ir(&module).expect_err("move must invalidate active referent");
    assert!(
        error.kode.starts_with("VUE-PERIFY-") || error.kode.starts_with("VUE-LOAN-"),
        "{}",
        error.kode
    );
}

#[test]
fn strict_hir_reference_region_merge_rejects_branch_and_loop_ending() {
    use vie_compiler::HirStmtKind;
    for source in [
        "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; jika benar {} jika tidak {} vout(r) }",
        "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; selama salah {} vout(r) }",
    ] {
        let program = vie_syntax::parse(source).unwrap();
        let mut module = compile(&program).unwrap();
        promote_local_borrow_to_hir_reference(&mut module, "r", vie_syntax::ReferenceKind::Shared);
        let function = module
            .hir
            .functions
            .iter_mut()
            .find(|f| f.name == "utama")
            .unwrap();
        let reference_id = match &function.body.statements[1].kind {
            HirStmtKind::Let { binding, .. } => binding.id,
            _ => panic!("borrow let"),
        };
        let end = vie_compiler::HirStmt {
            id: u32::MAX - 11,
            span: Default::default(),
            kind: HirStmtKind::EndBorrow {
                binding: reference_id,
            },
        };
        match &mut function.body.statements[2].kind {
            HirStmtKind::If { yes, .. } => yes.statements.push(end),
            HirStmtKind::Loop { body, .. } => body.statements.push(end),
            _ => panic!("branch or loop"),
        }
        let error = vie_compiler::llvm_ir(&module)
            .expect_err("may-active ended region must reject dereference after join");
        assert!(
            error.kode.starts_with("VUE-LOAN-") || error.kode.starts_with("VUE-PERIFY-"),
            "{}",
            error.kode
        );
    }
}

fn strict_reference_parameter_program(
    kind: vie_syntax::ReferenceKind,
    mutate: bool,
) -> vie_syntax::Program {
    use vie_syntax::{Expr, RegionId, Stmt, Type, UnaryOp};
    let source = if mutate {
        let borrow = if kind == vie_syntax::ReferenceKind::Exclusive {
            "vpinm"
        } else {
            "vpin"
        };
        format!(
            "fungsi kerja(r: i32) hasil void {{ r = 42 }} fungsi utama() hasil void {{ ubah x = 41; ubah r = {borrow} x; kerja(r); vakh r; vout(x) }}"
        )
    } else {
        let (borrow, binding) = if kind == vie_syntax::ReferenceKind::Exclusive {
            ("vpinm", "ubah")
        } else {
            ("vpin", "buat")
        };
        format!(
            "fungsi kerja(r: i32) hasil void {{ vout(r) }} fungsi utama() hasil void {{ ubah x = 41; {binding} r = {borrow} x; kerja(r); vakh r }}"
        )
    };
    let mut program = vie_syntax::parse(&source).unwrap();
    program.functions[0].params[0].ty = Type::Reference {
        kind,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    if mutate {
        let span = Default::default();
        program.functions[0].body.insert(
            0,
            Stmt::Print(
                Expr::Unary {
                    op: UnaryOp::Deref,
                    value: Box::new(Expr::Name("r".into(), span)),
                    span,
                },
                span,
            ),
        );
    } else {
        let Stmt::Print(value, span) = &mut program.functions[0].body[0] else {
            panic!("read")
        };
        *value = Expr::Unary {
            op: UnaryOp::Deref,
            value: Box::new(Expr::Name("r".into(), *span)),
            span: *span,
        };
    }
    let caller_let = program.functions[1]
        .body
        .iter_mut()
        .find_map(|stmt| {
            if let Stmt::Let { name, ty, .. } = stmt
                && name == "r"
            {
                Some(ty)
            } else {
                None
            }
        })
        .unwrap();
    *caller_let = Some(Type::Reference {
        kind,
        referent: Box::new(Type::I32),
        region: RegionId(700),
    });
    program
}

#[test]
fn strict_hir_reference_parameter_native_aliases_owner_without_ast_analysis() {
    let program = strict_reference_parameter_program(vie_syntax::ReferenceKind::Exclusive, true);
    let module =
        compile(&program).expect("strict HIR validates reference parameter and caller loan");
    assert!(
        module.functions.is_empty(),
        "strict-HIR output contains HIR only"
    );
    let ir = llvm_ir(&module).expect("strict HIR codegen verifies and runs Perify");
    assert!(
        ir.contains("call void @vie_kerja(ptr"),
        "reference ABI uses native pointer parameter"
    );
    let output = std::env::temp_dir().join(format!("vie-hir-ref-param-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR function reference build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n42\n");
}

#[test]
fn strict_hir_shared_reference_parameter_reads_but_rejects_write() {
    let read = strict_reference_parameter_program(vie_syntax::ReferenceKind::Shared, false);
    let module = compile(&read).expect("shared parameter read");
    let output =
        std::env::temp_dir().join(format!("vie-hir-ref-param-read-{}", std::process::id()));
    build_native(&module, &output).unwrap();
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n");

    let write = strict_reference_parameter_program(vie_syntax::ReferenceKind::Shared, true);
    assert_eq!(compile(&write).unwrap_err().kode, "VUE-REF-011");
}

#[test]
fn strict_hir_rejects_wrong_reference_parameter_type_and_duplicate_exclusive_alias() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let mut wrong_type = strict_reference_parameter_program(ReferenceKind::Exclusive, false);
    wrong_type.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I64),
        region: RegionId(0x8000_0000),
    };
    assert_eq!(compile(&wrong_type).unwrap_err().kode, "VUE-HIR-022");

    let mut duplicate = vie_syntax::parse("fungsi kerja(a: i32, b: i32) hasil void {} fungsi utama() hasil void { ubah x = 1; ubah r = vpinm x; kerja(r, r) }").unwrap();
    for (index, param) in duplicate.functions[0].params.iter_mut().enumerate() {
        param.ty = Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(0x8000_0000 + index as u32),
        };
    }
    let Stmt::Let { ty, .. } = &mut duplicate.functions[1].body[1] else {
        panic!("reference local")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(800),
    });
    assert_eq!(compile(&duplicate).unwrap_err().kode, "VUE-REF-016");
}

#[test]
fn strict_hir_native_sibling_field_references_cross_function_boundary() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let source = "struktur Pair { left: i32, right: i32 } fungsi setpair(a: i32, b: i32) hasil void { a = 12; b = 34 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 }; ubah a = vpinm data.left; ubah b = vpinm data.right; setpair(a, b); vakh a; vakh b; vout(data.left); vout(data.right) }";
    let mut program = vie_syntax::parse(source).unwrap();
    for (index, parameter) in program.functions[0].params.iter_mut().enumerate() {
        parameter.ty = Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(0x8000_0000 + index as u32),
        };
    }
    for (index, name) in ["a", "b"].iter().enumerate() {
        let Stmt::Let {
            name: actual, ty, ..
        } = &mut program.functions[1].body[index + 1]
        else {
            panic!("borrow local")
        };
        assert_eq!(actual, name);
        *ty = Some(Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(920 + index as u32),
        });
    }
    let module = compile(&program).expect("HIR resolves sibling regions and exclusive aliases");
    assert!(
        module.functions.is_empty(),
        "strict-HIR must not construct AST backend input"
    );
    let output =
        std::env::temp_dir().join(format!("vie-hir-ref-sibling-call-{}", std::process::id()));
    build_native(&module, &output).expect("native HIR reference call build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"12\n34\n");
}

#[test]
fn strict_hir_passes_nested_reference_fields_as_reference_arguments() {
    let source = r#"
struktur Leaf { shared: rujukan<i32>, }
struktur Box { leaf: Leaf, }
fungsi read_both(left: rujukan<i32>, right: rujukan<i32>) hasil void {
    vout(*left)
    vout(*right)
}
fungsi forward(value: rujukan<i32>) hasil rujukan<i32> { kembalikan value }
fungsi read(value: rujukan<i32>) hasil void { vout(*value) }
fungsi utama() hasil void {
    ubah number = 37
    ubah other = 38
    buat nested: Box = Box { leaf: Leaf { shared: vpin number } }
    buat another: Box = Box { leaf: Leaf { shared: vpin other } }
    read(nested.leaf.shared)
    read_both(nested.leaf.shared, another.leaf.shared)
    buat moved: Box = vlih nested
    read(moved.leaf.shared)
    read(forward(moved.leaf.shared))
}
"#;
    let program = vie_syntax::parse(source).expect("nested reference argument source parses");
    let module = compile(&program)
        .expect("field path and moved Struct reference provenance pass to a reference parameter");
    assert!(module.functions.is_empty(), "Strict-HIR avoids AST adapter");
    let output = std::env::temp_dir().join(format!(
        "vie-hir-nested-ref-argument-{}",
        std::process::id()
    ));
    build_native(&module, &output).expect("native build");
    let run = Command::new(&output).output().expect("native run");
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"37\n37\n38\n37\n37\n");
}

#[test]
fn strict_hir_rejects_conflicting_reference_field_arguments() {
    let source = r#"
struktur Pair { first: rujukan_eksklusif<i32>, second: rujukan_eksklusif<i32>, }
fungsi update(a: rujukan_eksklusif<i32>, b: rujukan_eksklusif<i32>) hasil void {}
fungsi utama() hasil void {
    ubah number = 1
    ubah first = vpinm number
    ubah second = vpinm number
    ubah pair: Pair = Pair { first: first, second: second }
    update(pair.first, pair.second)
}
"#;
    let program = vie_syntax::parse(source).expect("conflicting reference fields parse");
    let error = compile(&program).expect_err("exclusive aliases of one owner must conflict");
    assert!(
        error.kode.starts_with("VUE-LOAN-")
            || error.kode == "VUE-REF-016"
            || error.kode.starts_with("VUE-REF-")
            || error.kode.starts_with("VUE-PERIFY-"),
        "unexpected diagnostic {}",
        error.kode
    );
}

#[test]
fn strict_hir_native_reborrows_reference_fields_and_restores_parents() {
    let source = r#"
struktur Shared { r: rujukan<i32>, }
struktur Exclusive { r: rujukan_eksklusif<i32>, }
struktur Inner { value: rujukan_eksklusif<i32>, }
struktur Outer { inner: Inner, }
struktur Pair { left: rujukan_eksklusif<i32>, right: rujukan_eksklusif<i32>, }
fungsi utama() hasil void {
    ubah shared_owner = 11
    buat shared_parent: rujukan<i32> = vpin shared_owner
    buat shared: Shared = Shared { r: shared_parent }
    buat shared_child = vpin *shared.r
    vout(shared_child)
    vakh shared_child
    vout(*shared_parent)

    ubah exclusive_owner = 21
    ubah exclusive: Exclusive = Exclusive { r: vpinm exclusive_owner }
    ubah exclusive_child = vpinm *exclusive.r
    vout(exclusive_child)
    vakh exclusive_child
    vout(*exclusive.r)

    ubah nested_owner = 31
    ubah outer: Outer = Outer { inner: Inner { value: vpinm nested_owner } }
    ubah nested_child = vpinm *outer.inner.value
    vout(nested_child)
    vakh nested_child
    vout(*outer.inner.value)

    ubah left_owner = 41
    ubah right_owner = 42
    ubah pair: Pair = Pair {
        left: vpinm left_owner,
        right: vpinm right_owner,
    }
    buat left_child = vpin *pair.left
    vout(left_child)
    vout(*pair.right)
    vakh left_child
    vout(*pair.left)
}
"#;
    let program = vie_syntax::parse(source).expect("direct field reborrow source parses");
    let module = compile(&program).expect("field reborrows preserve parent-child loan paths");
    let output =
        std::env::temp_dir().join(format!("vie-hir-field-reborrow-{}", std::process::id()));
    build_native(&module, &output).expect("native reborrow build");
    let run = Command::new(&output)
        .output()
        .expect("native reborrow execution");
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"11\n11\n21\n21\n31\n31\n41\n42\n41\n");
}

#[test]
fn strict_hir_rejects_parent_access_during_exclusive_field_reborrow() {
    let source = r#"
struktur Exclusive { r: rujukan_eksklusif<i32>, }
fungsi utama() hasil void {
    ubah owner = 5
    ubah holder: Exclusive = Exclusive { r: vpinm owner }
    buat child = vpin *holder.r
    vout(*holder.r)
    vakh child
}
"#;
    let program = vie_syntax::parse(source).expect("parent conflict source parses");
    let error =
        compile(&program).expect_err("exclusive parent is suspended while child loan lives");
    assert_eq!(error.kode, "VUE-LOAN-020");
}

#[test]
fn strict_hir_rejects_exclusive_reborrow_from_shared_reference_field() {
    let source = r#"
struktur Shared { r: rujukan<i32>, }
fungsi utama() hasil void {
    ubah owner = 7
    buat parent: rujukan<i32> = vpin owner
    buat holder: Shared = Shared { r: parent }
    ubah child = vpinm *holder.r
    vakh child
}
"#;
    let program = vie_syntax::parse(source).expect("invalid reborrow source parses");
    let error = compile(&program).expect_err("shared parent cannot create exclusive child");
    assert_eq!(error.kode, "VUE-LOAN-018");
}

#[test]
fn strict_hir_native_reborrows_parameter_reference_fields() {
    let source = r#"
struktur Shared { r: rujukan<i32>, }
struktur Exclusive { r: rujukan_eksklusif<i32>, }
struktur Inner { value: rujukan_eksklusif<i32>, }
struktur Outer { inner: Inner, }
fungsi shared_value(data: Shared) hasil i32 {
    buat child: rujukan<i32> = vpin *data.r
    vout(*child)
    vakh child
    kembalikan *data.r
}
fungsi exclusive_value(data: Exclusive) hasil i32 {
    ubah child: rujukan_eksklusif<i32> = vpinm *data.r
    ubah result = *child
    vakh child
    kembalikan *data.r + result
}
fungsi nested_value(data: Outer) hasil i32 {
    ubah child: rujukan_eksklusif<i32> = vpinm *data.inner.value
    vakh child
    kembalikan *data.inner.value
}
fungsi consume(value: rujukan<i32>) hasil i32 { kembalikan *value }
fungsi forward(data: Shared) hasil i32 {
    buat child: rujukan<i32> = vpin *data.r
    ubah result = consume(child)
    vakh child
    kembalikan result + *data.r
}
fungsi read_two(left: Shared, right: Shared) hasil i32 {
    buat child: rujukan<i32> = vpin *left.r
    ubah result = *right.r
    vakh child
    kembalikan result + *left.r
}
fungsi utama() hasil void {
    ubah first = 10
    ubah second = 20
    ubah third = 30
    ubah fourth = 40
    ubah fifth = 50
    ubah s1: Shared = Shared { r: vpin first }
    ubah s2: Shared = Shared { r: vpin second }
    ubah e1: Exclusive = Exclusive { r: vpinm third }
    ubah outer: Outer = Outer { inner: Inner { value: vpinm fourth } }
    ubah s3: Shared = Shared { r: vpin fifth }
    vout(shared_value(s1))
    vout(exclusive_value(e1))
    vout(nested_value(outer))
    vout(forward(s1))
    vout(read_two(s2, s3))
}
"#;
    let program = vie_syntax::parse(source).expect("parameter field reborrow source parses");
    let module = compile(&program).expect("parameter-origin loans support scoped reborrows");
    let output = std::env::temp_dir().join(format!(
        "vie-hir-param-field-reborrow-{}",
        std::process::id()
    ));
    build_native(&module, &output).expect("native parameter reborrow build");
    let run = Command::new(&output)
        .output()
        .expect("native parameter reborrow execution");
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"10\n10\n60\n40\n20\n70\n");
}

#[test]
fn strict_hir_rejects_parameter_parent_access_and_shared_to_exclusive_reborrow() {
    let conflict = r#"
struktur Exclusive { r: rujukan_eksklusif<i32>, }
fungsi bad(data: Exclusive) hasil i32 {
    buat child: rujukan<i32> = vpin *data.r
    kembalikan *data.r
}
fungsi utama() hasil void {
    ubah owner = 5
    ubah data: Exclusive = Exclusive { r: vpinm owner }
    vout(bad(data))
}
"#;
    let program = vie_syntax::parse(conflict).expect("parameter parent conflict parses");
    assert_eq!(
        compile(&program)
            .expect_err("exclusive parent remains suspended while child is live")
            .kode,
        "VUE-LOAN-020"
    );

    let wrong_kind = r#"
struktur Shared { r: rujukan<i32>, }
fungsi bad(data: Shared) hasil i32 {
    ubah child: rujukan_eksklusif<i32> = vpinm *data.r
    vakh child
    kembalikan *data.r
}
fungsi utama() hasil void {
    ubah owner = 5
    buat data: Shared = Shared { r: vpin owner }
    vout(bad(data))
}
"#;
    let program = vie_syntax::parse(wrong_kind).expect("parameter kind mismatch parses");
    assert_eq!(
        compile(&program)
            .expect_err("shared parameter loan cannot be reborrowed exclusively")
            .kode,
        "VUE-LOAN-018"
    );

    let aliased_parameters = r#"
struktur Exclusive { r: rujukan_eksklusif<i32>, }
fungsi bad(left: Exclusive, right: Exclusive) hasil void {}
fungsi utama() hasil void {
    ubah owner = 9
    ubah value: Exclusive = Exclusive { r: vpinm owner }
    bad(value, value)
}
"#;
    let program = vie_syntax::parse(aliased_parameters).expect("alias parameter source parses");
    assert_eq!(
        compile(&program)
            .expect_err("one exclusive field loan cannot initialize two reference parameters")
            .kode,
        "VUE-REF-016"
    );
}

#[test]
fn strict_hir_call_summary_keeps_nested_reference_field_loans_on_their_origins() {
    let source = r#"
struktur InnerRefs {
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
}
struktur OuterRefs { inner: InnerRefs, }
fungsi relay(value: rujukan_eksklusif<i32>) hasil rujukan_eksklusif<i32> {
    kembalikan value
}
fungsi combine(
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
) hasil OuterRefs {
    kembalikan OuterRefs {
        inner: InnerRefs { left: relay(left), right: relay(right) },
    }
}
fungsi utama() hasil void {
    ubah left_owner = 10
    ubah right_owner = 20
    ubah left_parent: rujukan_eksklusif<i32> = vpinm left_owner
    ubah right_parent: rujukan_eksklusif<i32> = vpinm right_owner
    ubah refs = combine(left_parent, right_parent)
    ubah left_child = vpinm *refs.inner.left
    ubah right_child = vpinm *refs.inner.right
    left_child = 11
    right_child = 21
    vakh left_child
    vakh right_child
    vout(*refs.inner.left)
    vout(*refs.inner.right)
    vakh left_parent
    vakh right_parent
}
"#;
    let program = vie_syntax::parse(source).expect("nested Call reference source parses");
    let module = compile(&program)
        .expect("summary maps each nested result path to its corresponding argument loan");
    let output =
        std::env::temp_dir().join(format!("vie-hir-call-origin-paths-{}", std::process::id()));
    build_native(&module, &output).expect("native nested Call reference test builds");
    let run = Command::new(&output)
        .output()
        .expect("native nested Call reference test executes");
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"11\n21\n");
}

#[test]
fn strict_hir_call_summary_still_rejects_duplicate_exclusive_actual_loan() {
    let source = r#"
struktur PairRefs {
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
}
fungsi relay(value: rujukan_eksklusif<i32>) hasil rujukan_eksklusif<i32> {
    kembalikan value
}
fungsi duplicate(
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
) hasil PairRefs {
    kembalikan PairRefs { left: relay(left), right: relay(right) }
}
fungsi utama() hasil void {
    ubah owner = 3
    ubah parent: rujukan_eksklusif<i32> = vpinm owner
    ubah refs = duplicate(parent, parent)
    vout(*refs.left + *refs.right)
}
"#;
    let program = vie_syntax::parse(source).expect("duplicate exclusive origin parses");
    assert_eq!(
        compile(&program)
            .expect_err("one exclusive loan cannot be supplied to two parameter origins")
            .kode,
        "VUE-REF-016"
    );
}

#[test]
fn strict_hir_reference_field_projection_from_call_keeps_loan_paths() {
    let positive = r#"
struktur PairRefs {
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
}
struktur InnerRefs { pair: PairRefs, }
struktur OuterRefs { inner: InnerRefs, }
fungsi relay(value: rujukan_eksklusif<i32>) hasil rujukan_eksklusif<i32> {
    kembalikan value
}
fungsi combine(
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
) hasil OuterRefs {
    kembalikan OuterRefs {
        inner: InnerRefs {
            pair: PairRefs { left: relay(left), right: relay(right) },
        },
    }
}
fungsi consume(
    left: rujukan_eksklusif<i32>,
    right: rujukan_eksklusif<i32>,
) hasil void {}
fungsi utama() hasil void {
    ubah x = 4
    ubah y = 8
    ubah left: rujukan_eksklusif<i32> = vpinm x
    ubah right: rujukan_eksklusif<i32> = vpinm y
    consume(
        combine(left, right).inner.pair.left,
        combine(left, right).inner.pair.right,
    )
    vakh left
    vakh right
}
"#;
    let program = vie_syntax::parse(positive).expect("projected Call reference source parses");
    let module =
        compile(&program).expect("Call field projection maps to only its summarized argument loan");
    let output =
        std::env::temp_dir().join(format!("vie-hir-call-field-path-{}", std::process::id()));
    build_native(&module, &output).expect("projected Call loan native build");
    let run = Command::new(&output)
        .output()
        .expect("projected Call loan native execution");
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());

    let negative = positive.replace(
        "combine(left, right).inner.pair.right,",
        "combine(left, right).inner.pair.left,",
    );
    let program = vie_syntax::parse(&negative).expect("aliased Call field source parses");
    assert_eq!(
        compile(&program)
            .expect_err("same exclusive origin extracted from Calls cannot alias twice")
            .kode,
        "VUE-REF-016"
    );
}

#[test]
fn strict_hir_reference_parameter_rejects_kind_mismatch_and_owner_move() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let mut wrong_kind = strict_reference_parameter_program(ReferenceKind::Shared, false);
    wrong_kind.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    assert_eq!(compile(&wrong_kind).unwrap_err().kode, "VUE-HIR-022");

    let mut moved = strict_reference_parameter_program(ReferenceKind::Exclusive, true);
    let Stmt::Let { ty, .. } = &mut moved.functions[1].body[1] else {
        panic!("reference binding")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(940),
    });
    moved.functions[1].body.insert(
        3,
        Stmt::Let {
            name: "moved".into(),
            mutable: false,
            ty: None,
            value: vie_syntax::Expr::Move {
                value: Box::new(vie_syntax::Expr::Name("x".into(), Default::default())),
                span: Default::default(),
            },
            span: Default::default(),
        },
    );
    assert!(
        compile(&moved).is_err(),
        "Perify must reject moving an owner with a live reference passed through a call"
    );
}

fn strict_reference_return_program(kind: vie_syntax::ReferenceKind) -> vie_syntax::Program {
    use vie_syntax::{RegionId, Stmt, Type};
    let source = if kind == vie_syntax::ReferenceKind::Exclusive {
        "fungsi identitas(r: i32) hasil i32 { kembalikan r } fungsi utama() hasil void { ubah x = 41; jika benar { ubah r = vpinm x; ubah returned_ref = identitas(r); returned_ref = 42 } vout(x) }"
    } else {
        "fungsi identitas(r: i32) hasil i32 { kembalikan r } fungsi utama() hasil void { ubah x = 41; jika benar { buat r = vpin x; buat returned_ref = identitas(r); vout(returned_ref) } vout(x) }"
    };
    let mut program = vie_syntax::parse(source).unwrap();
    let reference = Type::Reference {
        kind,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    program.functions[0].params[0].ty = reference.clone();
    program.functions[0].result = reference;
    let caller_reference = Type::Reference {
        kind,
        referent: Box::new(Type::I32),
        region: RegionId(900),
    };
    let main = &mut program.functions[1];
    let old_body = std::mem::take(&mut main.body);
    let owner_decl = old_body[0].clone();
    let owner_read = old_body.last().unwrap().clone();
    let (condition, mut scoped, no, if_span) = match old_body[1].clone() {
        Stmt::If {
            cond,
            yes,
            no,
            span,
        } => (cond, yes, no, span),
        _ => panic!("reference borrower scope"),
    };
    let Stmt::Let { ty, .. } = &mut scoped[0] else {
        panic!("reference borrow")
    };
    *ty = Some(caller_reference);
    if kind == vie_syntax::ReferenceKind::Shared {
        let span = Default::default();
        let Stmt::Print(value, _) = &mut scoped[2] else {
            panic!("shared result read")
        };
        *value = vie_syntax::Expr::Unary {
            op: vie_syntax::UnaryOp::Deref,
            value: Box::new(vie_syntax::Expr::Name("returned_ref".into(), span)),
            span,
        };
    }
    main.body = vec![
        owner_decl,
        Stmt::If {
            cond: condition,
            yes: scoped,
            no,
            span: if_span,
        },
        owner_read,
    ];
    program
}

#[test]
fn strict_hir_reference_return_native_alias_and_shared_read_without_ast_analysis() {
    for (kind, expected) in [
        (vie_syntax::ReferenceKind::Exclusive, b"42\n".as_slice()),
        (vie_syntax::ReferenceKind::Shared, b"41\n41\n".as_slice()),
    ] {
        let program = strict_reference_return_program(kind);
        let module =
            compile(&program).expect("strict HIR validates symbolic return origin and caller loan");
        assert!(
            module.functions.is_empty(),
            "strict path retains no AST adapter functions"
        );
        vie_compiler::hir::verify(&module.hir).expect("HIR provenance verifies independently");
        let output = std::env::temp_dir().join(format!(
            "vie-strict-ref-return-{}-{}",
            std::process::id(),
            expected.len()
        ));
        build_native(&module, &output).expect("strict-HIR native reference return");
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, expected);
    }
}

#[test]
fn strict_hir_reference_return_rejects_wrong_origin_and_owner_access_during_loan() {
    use vie_syntax::{Expr, RegionId, Stmt, Type};
    let mut wrong_origin = strict_reference_return_program(vie_syntax::ReferenceKind::Shared);
    wrong_origin.functions[0].body[0] =
        Stmt::Return(Some(Expr::Int(7, Default::default())), Default::default());
    assert!(
        compile(&wrong_origin).is_err(),
        "return must be the declared parameter itself"
    );

    let mut owner_read = strict_reference_return_program(vie_syntax::ReferenceKind::Exclusive);
    if let Stmt::If { yes, .. } = &mut owner_read.functions[1].body[1] {
        yes.insert(
            2,
            Stmt::EndBorrow {
                name: "r".into(),
                span: Default::default(),
            },
        );
        yes.insert(
            3,
            Stmt::Print(
                Expr::Name("x".into(), Default::default()),
                Default::default(),
            ),
        );
    }
    assert!(
        compile(&owner_read).is_err(),
        "exclusive returned loan still locks owner reads"
    );

    let mut local_escape = vie_syntax::parse("fungsi bad(r: i32) hasil i32 { ubah owner = 7; buat local_ref = vpin owner; kembalikan local_ref } fungsi utama() hasil void {}").unwrap();
    let shared = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    local_escape.functions[0].params[0].ty = shared.clone();
    local_escape.functions[0].result = shared;
    if let Stmt::Let { ty, .. } = &mut local_escape.functions[0].body[1] {
        *ty = Some(Type::Reference {
            kind: vie_syntax::ReferenceKind::Shared,
            referent: Box::new(Type::I32),
            region: RegionId(12),
        });
    }
    assert!(
        compile(&local_escape).is_err(),
        "strict HIR rejects a local owner escape"
    );

    let mut branch_origin = vie_syntax::parse("fungsi choose(flag: bool, a: i32, b: i32) hasil i32 { jika flag { kembalikan a } jika tidak { kembalikan b } } fungsi utama() hasil void {}").unwrap();
    let first = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    branch_origin.functions[0].params[1].ty = first.clone();
    branch_origin.functions[0].params[2].ty = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0001),
    };
    branch_origin.functions[0].result = first;
    assert!(
        compile(&branch_origin).is_err(),
        "strict HIR rejects path-dependent return origins"
    );

    let mut owner_move = strict_reference_return_program(vie_syntax::ReferenceKind::Exclusive);
    if let Stmt::If { yes, .. } = &mut owner_move.functions[1].body[1] {
        yes.insert(
            2,
            Stmt::Let {
                name: "moved_owner".into(),
                mutable: false,
                ty: None,
                value: Expr::Move {
                    value: Box::new(Expr::Name("x".into(), Default::default())),
                    span: Default::default(),
                },
                span: Default::default(),
            },
        );
    }
    assert!(
        compile(&owner_move).is_err(),
        "strict HIR rejects moving owner under returned exclusive loan"
    );

    let mut shared_write = strict_reference_return_program(vie_syntax::ReferenceKind::Shared);
    if let Stmt::If { yes, .. } = &mut shared_write.functions[1].body[1] {
        yes.insert(
            3,
            Stmt::Assign {
                name: "x".into(),
                value: Expr::Int(8, Default::default()),
                span: Default::default(),
            },
        );
    }
    assert!(
        compile(&shared_write).is_err(),
        "strict HIR rejects owner write under returned shared loan"
    );

    let mut forged = strict_reference_return_program(vie_syntax::ReferenceKind::Shared);
    forged.functions[0].result = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0001),
    };
    assert!(
        compile(&forged).is_err(),
        "result origin region must resolve to a formal parameter"
    );
}

#[test]
fn strict_hir_public_reference_source_builds_and_runs_without_ast_analysis() {
    let program = vie_syntax::parse(include_str!("../../../contoh/rujukan.un"))
        .expect("public reference .un source parses");
    let module = compile(&program).expect("strict HIR validates public reference source");
    assert!(
        module.functions.is_empty(),
        "strict pipeline does not retain AST backend functions"
    );
    vie_compiler::hir::verify(&module.hir).expect("strict HIR verifies origin and loan provenance");
    let output = std::env::temp_dir().join(format!(
        "vie-public-reference-strict-{}",
        std::process::id()
    ));
    build_native(&module, &output).expect("strict-HIR native build from .un source");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n43\n");
}

#[test]
fn strict_hir_public_reference_syntax_rejects_shared_write_and_kind_mismatch() {
    let shared_write = vie_syntax::parse("fungsi tulis_bersama(nilai: rujukan<i32>) hasil void { nilai = 9 } fungsi utama() hasil void {}").unwrap();
    assert!(
        compile(&shared_write).is_err(),
        "strict HIR rejects writes through shared references"
    );

    let mismatch = vie_syntax::parse("fungsi ubah_nilai(nilai: rujukan_eksklusif<i32>) hasil void { nilai = 9 } fungsi utama() hasil void { ubah pemilik = 1; buat bersama: rujukan<i32> = vpin pemilik; ubah_nilai(bersama) }").unwrap();
    assert!(
        compile(&mismatch).is_err(),
        "strict HIR rejects shared/exclusive mismatch"
    );
}

#[test]
fn strict_hir_struct_reference_fields_build_and_run_from_public_source() {
    let program = vie_syntax::parse(include_str!("../../../contoh/rujukan_struct.un"))
        .expect("Struct reference source parses");
    let module = compile(&program).expect("strict HIR verifies Struct field provenance");
    assert!(
        module.functions.is_empty(),
        "strict HIR does not invoke AST backend analysis"
    );
    vie_compiler::hir::verify(&module.hir)
        .expect("HIR verifier validates reference field types and regions");
    let output = std::env::temp_dir().join(format!(
        "vie-strict-struct-reference-{}",
        std::process::id()
    ));
    build_native(&module, &output).expect("strict HIR native build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n41\n42\n");
}

#[test]
fn strict_hir_rejects_conflicting_owner_access_with_struct_reference_field() {
    let program = vie_syntax::parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x }; x = 2 }").unwrap();
    assert!(
        compile(&program).is_err(),
        "strict HIR rejects owner write under active shared field loan"
    );

    let owner_move = vie_syntax::parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x }; buat y = vlih x }").unwrap();
    assert!(
        compile(&owner_move).is_err(),
        "strict HIR rejects owner move under active field loan"
    );

    let exclusive_read = vie_syntax::parse("struktur S { r: rujukan_eksklusif<i32>, } fungsi utama() hasil void { ubah x = 1; ubah s: S = S { r: vpinm x }; vout(x) }").unwrap();
    assert!(
        compile(&exclusive_read).is_err(),
        "strict HIR rejects owner read under active exclusive field loan"
    );

    let conflicting_multi = vie_syntax::parse("struktur S { a: rujukan_eksklusif<i32>, b: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { a: vpinm x, b: vpin x } }").unwrap();
    assert!(
        compile(&conflicting_multi).is_err(),
        "strict HIR rejects conflicting exclusive and shared borrows in same Struct"
    );

    let nested_escape = vie_syntax::parse("struktur Inner { r: rujukan<i32>, } struktur Outer { inner: Inner, } fungsi buat_o() hasil Outer { ubah x = 1; kembalikan Outer { inner: Inner { r: vpin x } } } fungsi utama() hasil void {}").unwrap();
    assert_eq!(compile(&nested_escape).unwrap_err().kode, "VUE-REF-025");

    let escape_sig = vie_syntax::parse("struktur S { r: rujukan<i32>, } fungsi buat_s() hasil S { ubah x = 1; kembalikan S { r: vpin x } } fungsi utama() hasil void {}").unwrap();
    assert_eq!(compile(&escape_sig).unwrap_err().kode, "VUE-REF-025");

    let reassign_construct = vie_syntax::parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; ubah y = 2; ubah s: S = S { r: vpin x }; s = S { r: vpin y }; y = 3 }").unwrap();
    assert_eq!(
        compile(&reassign_construct).unwrap_err().kode,
        "VUE-LOAN-015"
    );

    let temp_construct_deref = vie_syntax::parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; vout(*S { r: vpin x }.r) }").unwrap();
    assert_eq!(
        compile(&temp_construct_deref).unwrap_err().kode,
        "VUE-LOAN-002"
    );
}

#[test]
fn strict_hir_phase3e_multi_field_nested_signature_and_reassignment_native() {
    let source = r#"
struktur Pasangan {
    baca: rujukan<i32>,
    tulis: rujukan_eksklusif<i32>,
}

struktur Dalam {
    kiri: rujukan_eksklusif<i32>,
    kanan: rujukan_eksklusif<i32>,
}

struktur Luar {
    dalam: Dalam,
    label: i32,
}

fungsi teruskan_luar(o: Luar) hasil Luar {
    kembalikan o
}

fungsi utama() hasil void {
    ubah a = 10
    ubah b = 20
    ubah c = 30
    jika benar {
        ubah p: Pasangan = Pasangan { baca: vpin a, tulis: vpinm b }
        p.tulis = 25
        vout(*p.baca + *p.tulis)
    } jika tidak {}
    vout(b)

    jika benar {
        ubah l: Luar = Luar {
            dalam: Dalam { kiri: vpinm a, kanan: vpinm c },
            label: 7,
        }
        ubah l2: Luar = teruskan_luar(vlih l)
        l2.dalam.kiri = 15
        l2.dalam.kanan = 35
        vout(*l2.dalam.kiri + *l2.dalam.kanan + l2.label)
    } jika tidak {}
    vout(a)
    vout(c)
}
"#;
    let program = vie_syntax::parse(source).expect("strict HIR Phase 3E parses");
    let module = compile(&program).expect("strict HIR Phase 3E compiles");
    assert!(module.functions.is_empty());
    vie_compiler::hir::verify(&module.hir).expect("HIR verifier accepts Phase 3E");
    let output = std::env::temp_dir().join(format!("vie-strict-phase3e-{}", std::process::id()));
    build_native(&module, &output).expect("strict HIR Phase 3E native build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"35\n25\n57\n15\n35\n");
}

#[test]
fn strict_hir_phase3e_rejects_invalid_hir_provenance_and_dangling_branch() {
    let dangling = vie_syntax::parse(
        "struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; ubah s: S = S { r: vpin x }; jika benar { ubah y = 2; s = S { r: vpin y } } jika tidak {} }",
    )
    .unwrap();
    assert_eq!(compile(&dangling).unwrap_err().kode, "VUE-REF-025");

    let mixed_return = vie_syntax::parse(
        "struktur S { r: rujukan<i32>, } fungsi f(p: S, c: bool) hasil S { ubah x = 1; ubah s: S = S { r: vpin x }; jika c { s = p } jika tidak {} kembalikan s } fungsi utama() hasil void {}",
    )
    .unwrap();
    assert_eq!(compile(&mixed_return).unwrap_err().kode, "VUE-REF-025");

    // Mutate HIR directly to inject an invalid non-sequential LoanId in Construct
    let valid = vie_syntax::parse(
        "struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x } }",
    )
    .unwrap();
    let mut hir = compile(&valid).unwrap().hir;
    if let vie_compiler::hir::HirStmtKind::Let { value, .. } =
        &mut hir.functions[0].body.statements[1].kind
        && let vie_compiler::hir::HirExprKind::Construct { fields, .. } = &mut value.kind
        && let vie_syntax::Type::Reference { region, .. } = &mut fields[0].1.ty
    {
        region.0 = 99;
    }
    assert_eq!(
        vie_compiler::hir::verify(&hir).unwrap_err().kode,
        "VUE-HIR-038"
    );
}

#[test]
fn strict_hir_self_hosting_builtins_and_struct_text_run_natively() {
    let source = r#"
struktur Item {
    id: i32,
    nama: teks,
}

fungsi utama() hasil void {
    buat item = Item { id: 10, nama: "strict" }
    vout(item.id)
    vout(item.nama)

    buat di = daftar_i32_buat()
    daftar_i32_tambah(di, 11)
    daftar_i32_tambah(di, 22)
    pastikan(daftar_i32_panjang(di) == 2)
    pastikan(daftar_i32_ambil(di, 1) == 22)

    buat dt = daftar_teks_buat()
    daftar_teks_tambah(dt, "uni")
    daftar_teks_tambah(dt, "corn")
    buat s = daftar_teks_gabung(dt)
    pastikan(teks_sama(s, "unicorn"))
    pastikan(varg_jumlah() >= 1)
    vout(s)
}
"#;
    let program = vie_syntax::parse(source).unwrap();
    let module = compile(&program).expect("strict-HIR compiles self-hosting builtins");
    let output =
        std::env::temp_dir().join(format!("vie-strict-hir-builtins-{}", std::process::id()));
    build_native(&module, &output).expect("strict-HIR native build");
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"10\nstrict\nunicorn\n");
}

#[test]
fn strict_hir_verifier_rejects_unknown_struct_reference_parameter() {
    let source = "fungsi terima(nilai: rujukan<i32>) hasil void {} fungsi utama() hasil void {}";
    let program = vie_syntax::parse(source).expect("valid reference parameter source");
    let mut module = compile(&program).expect("valid HIR module");

    let function = module
        .hir
        .functions
        .iter_mut()
        .find(|function| function.name == "terima")
        .expect("terima function exists");

    function.params[0].ty = vie_syntax::Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(vie_syntax::Type::Struct("TidakTerdaftar".into())),
        region: vie_syntax::RegionId(0x8000_0001),
    };

    let error = vie_compiler::hir::verify(&module.hir)
        .expect_err("HIR verifier must reject unknown struct reference parameter");

    assert_eq!(error.kode, "VUE-HIR-051");
}

#[test]
fn strict_hir_compile_rejects_unknown_struct_reference_parameter() {
    let source = "
        fungsi terima(nilai: rujukan<TidakTerdaftar>) hasil void {}
        fungsi utama() hasil void {}
    ";
    let program = vie_syntax::parse(source).expect("parser menerima bentuk signature reference");

    let error = vie_compiler::compile(&program)
        .expect_err("Strict-HIR harus menolak referent Struct yang tidak dikenal");

    assert_eq!(error.kode, "VUE-HIR-051");
}

#[test]
fn strict_hir_struct_return_tracks_reference_provenance_per_field() {
    let valid = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi combine(left: Pair, right: Pair) hasil Pair {
    kembalikan Pair { left: left.left, right: right.right }
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(valid).expect("two-parameter provenance parses");
    compile(&program).expect("each returned reference field comes from a parameter");

    let local_escape = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi bad(input: Pair) hasil Pair {
    ubah local = 7
    kembalikan Pair { left: input.left, right: Slot { r: vpin local } }
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(local_escape).expect("mixed-origin source parses");
    let error =
        compile(&program).expect_err("a local reference in any result field must be rejected");
    assert_eq!(error.kode, "VUE-REF-025");
}

#[test]
fn strict_hir_assigning_nested_reference_subtree_updates_only_that_path() {
    let valid = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi replace(left: Pair, right: Pair) hasil Pair {
    ubah result: Pair = left
    result.left = right.right
    kembalikan result
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(valid).expect("nested subtree assignment parses");
    compile(&program).expect("assignment updates left provenance and keeps right provenance");

    let local_replacement = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi bad(input: Pair) hasil Pair {
    ubah local = 7
    ubah result: Pair = input
    result.left = Slot { r: vpin local }
    kembalikan result
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(local_replacement).expect("local subtree assignment parses");
    let error = compile(&program).expect_err("field assignment must not hide local provenance");
    assert_eq!(error.kode, "VUE-REF-025");
}

#[test]
fn strict_hir_assign_field_ends_replaced_loan_and_tracks_new_path_loan() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Boxed { slot: Slot }
fungsi utama() hasil void {
    ubah old_owner = 10
    ubah new_owner = 20
    ubah boxed: Boxed = Boxed { slot: Slot { r: vpin old_owner } }
    boxed.slot = Slot { r: vpin new_owner }
    old_owner = 11
    vout(*boxed.slot.r)
}
"#;
    let program = vie_syntax::parse(source).expect("field replacement parses");
    let module = compile(&program).expect("old loan ends and replacement loan remains active");
    let output =
        std::env::temp_dir().join(format!("vie-hir-field-loan-replace-{}", std::process::id()));
    build_native(&module, &output).expect("native build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"20\n");

    let conflicting = r#"
struktur Slot { r: rujukan<i32> }
struktur Boxed { slot: Slot }
fungsi utama() hasil void {
    ubah old_owner = 10
    ubah new_owner = 20
    ubah boxed: Boxed = Boxed { slot: Slot { r: vpin old_owner } }
    boxed.slot = Slot { r: vpin new_owner }
    new_owner = 21
}
"#;
    let program = vie_syntax::parse(conflicting).expect("new-loan conflict parses");
    let error = compile(&program).expect_err("new loan must protect its owner");
    assert_eq!(error.kode, "VUE-LOAN-015");
}

#[test]
fn strict_hir_rejects_endborrow_for_out_of_scope_binding_and_checks_assignment_ids() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah owner = 1
    ubah boxed: Slot = Slot { r: vpin owner }
    boxed = Slot { r: vpin owner }
}
"#;
    let program = vie_syntax::parse(source).expect("construct assignment parses");
    let mut module = compile(&program).expect("well-formed assignment HIR");
    let assignment = module.hir.functions[0]
        .body
        .statements
        .iter_mut()
        .find(|stmt| matches!(stmt.kind, vie_compiler::hir::HirStmtKind::Assign { .. }))
        .expect("whole assignment exists");
    if let vie_compiler::hir::HirStmtKind::Assign { value, .. } = &mut assignment.kind
        && let vie_compiler::hir::HirExprKind::Construct { fields, .. } = &mut value.kind
        && let vie_syntax::Type::Reference { region, .. } = &mut fields[0].1.ty
    {
        region.0 = 99;
    }
    assert_eq!(
        vie_compiler::hir::verify(&module.hir).unwrap_err().kode,
        "VUE-HIR-038"
    );
}

#[test]
fn strict_hir_assign_field_keeps_old_loan_alive_through_another_holder() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Boxed { slot: Slot }
fungsi utama() hasil void {
    ubah old_owner = 10
    ubah new_owner = 20
    ubah boxed: Boxed = Boxed { slot: Slot { r: vpin old_owner } }
    buat alias: Slot = boxed.slot
    boxed.slot = Slot { r: vpin new_owner }
    old_owner = 11
}
"#;
    let program = vie_syntax::parse(source).expect("aliased holder source parses");
    let error = compile(&program).expect_err("the old loan remains held by alias");
    assert_eq!(error.kode, "VUE-LOAN-015");
}

#[test]
fn strict_hir_verifier_rejects_endborrow_for_unknown_binding() {
    let source = "fungsi utama() hasil void { ubah owner = 1; buat pin = vpin owner; vakh pin }";
    let program = vie_syntax::parse(source).expect("valid EndBorrow source parses");
    let mut module = compile(&program).expect("valid borrower program");
    let owner = module.hir.functions[0]
        .body
        .statements
        .iter()
        .find_map(|stmt| match &stmt.kind {
            vie_compiler::hir::HirStmtKind::Let { binding, .. } if binding.name == "owner" => {
                Some(binding.id)
            }
            _ => None,
        })
        .expect("owner binding exists");
    let end = module.hir.functions[0]
        .body
        .statements
        .iter_mut()
        .find(|stmt| matches!(stmt.kind, vie_compiler::hir::HirStmtKind::EndBorrow { .. }))
        .expect("EndBorrow exists");
    if let vie_compiler::hir::HirStmtKind::EndBorrow { binding } = &mut end.kind {
        *binding = owner;
    }
    assert_eq!(
        vie_compiler::hir::verify(&module.hir).unwrap_err().kode,
        "VUE-HIR-039"
    );
}

#[test]
fn strict_hir_assign_field_loan_replacement_joins_conservatively_in_branch_and_loop() {
    let branch = r#"
struktur Slot { r: rujukan<i32> }
struktur Boxed { slot: Slot }
fungsi utama() hasil void {
    ubah first = 1
    ubah second = 2
    ubah boxed: Boxed = Boxed { slot: Slot { r: vpin first } }
    jika benar {
        boxed.slot = Slot { r: vpin second }
    } jika tidak {}
    first = 3
}


"#;
    let program = vie_syntax::parse(branch).expect("branch replacement parses");
    assert_eq!(
        compile(&program)
            .expect_err("old loan may remain active on else path")
            .kode,
        "VUE-LOAN-015"
    );

    let loop_source = r#"
struktur Slot { r: rujukan<i32> }
struktur Boxed { slot: Slot }
fungsi utama() hasil void {
    ubah first = 1
    ubah second = 2
    ubah boxed: Boxed = Boxed { slot: Slot { r: vpin first } }
    ubah once = benar
    selama once {
        boxed.slot = Slot { r: vpin second }
        hentikan
    }
    second = 3
}
"#;
    let program = vie_syntax::parse(loop_source).expect("loop replacement parses");
    assert_eq!(
        compile(&program)
            .expect_err("loop join must preserve possible replacement loan")
            .kode,
        "VUE-LOAN-015"
    );
}

#[test]
fn strict_hir_interprocedural_struct_reference_summary_preserves_parameter_paths() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi relay(first: Pair, second: Pair) hasil Pair {
    kembalikan combine(first, second)
}
fungsi combine(first: Pair, second: Pair) hasil Pair {
    kembalikan Pair { left: first.left, right: second.right }
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(source).expect("forward call summary source parses");
    compile(&program).expect("field origins stay tied to their respective parameters");
}

#[test]
fn strict_hir_interprocedural_summary_ignores_unreturned_local_argument() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi select_second(noise: Pair, source: Pair) hasil Slot {
    kembalikan source.right
}
fungsi choose(source: Pair) hasil Slot {
    ubah local = 7
    ubah noise: Pair = Pair { left: Slot { r: vpin local }, right: source.right }
    kembalikan select_second(noise, source)
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(source).expect("local argument summary source parses");
    compile(&program).expect("result depends on parameter 1, not local-bearing parameter 0");
}

#[test]
fn strict_hir_interprocedural_summary_rejects_local_origin_after_forwarding() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi forward(value: Pair) hasil Pair { kembalikan value }
fungsi bad(input: Pair) hasil Pair {
    ubah local = 7
    kembalikan forward(Pair { left: Slot { r: vpin local }, right: input.right })
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(source).expect("local forwarding source parses");
    assert_eq!(
        compile(&program)
            .expect_err("local origin through Call must be rejected")
            .kode,
        "VUE-REF-025"
    );
}

#[test]
fn strict_hir_recursive_reference_summary_requires_a_parameter_origin_path() {
    let valid = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi recurse(value: Pair, count: i32) hasil Slot {
    jika count == 0 {
        kembalikan value.left
    } jika tidak {
        kembalikan recurse(value, count - 1)
    }
}


fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(valid).expect("recursive source parses");
    compile(&program).expect("recursive summary reaches the parameter-origin fixed point");

    let invalid = r#"
struktur Slot { r: rujukan<i32> }
fungsi recurse() hasil Slot { kembalikan recurse() }
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(invalid).expect("origin-free recursion parses");
    assert_eq!(
        compile(&program)
            .expect_err("recursive bottom without parameter origin is unproven")
            .kode,
        "VUE-REF-025"
    );
}

#[test]
fn strict_hir_mutual_recursive_summaries_converge_from_a_parameter_origin() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi first(value: Pair, choose: bool) hasil Slot {
    jika choose {
        kembalikan value.left
    } jika tidak {
        kembalikan second(value)
    }
}
fungsi second(value: Pair) hasil Slot {
    kembalikan first(value, benar)
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(source).expect("mutually recursive source parses");
    compile(&program).expect("the recursive SCC has a parameter-origin path");
}

#[test]
fn strict_hir_call_summary_joins_branch_origins_and_rejects_local_actual() {
    let valid = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi select(a: Pair, b: Pair, condition: bool) hasil Slot {
    jika condition {
        kembalikan a.left
    } jika tidak {
        kembalikan b.right
    }
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(valid).expect("branch origin source parses");
    compile(&program).expect("both possible returned origins are parameters");

    let local = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi select(a: Pair, b: Pair, condition: bool) hasil Slot {
    jika condition {
        kembalikan a.left
    } jika tidak {
        kembalikan b.right
    }
}
fungsi bad(input: Pair, condition: bool) hasil Slot {
    ubah owner = 1
    ubah local: Pair = Pair { left: Slot { r: vpin owner }, right: input.right }
    kembalikan select(local, input, condition)
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(local).expect("local branch actual source parses");
    assert_eq!(
        compile(&program)
            .expect_err("one possible branch returns a local origin")
            .kode,
        "VUE-REF-025"
    );
}

#[test]
fn strict_hir_summary_preserves_nested_field_move_same_argument_and_call_origins() {
    let source = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
struktur Nested { first: Slot, second: Slot }
struktur Outer { nested: Nested, tail: Slot }
fungsi pair(first: Slot, second: Slot) hasil Pair {
    kembalikan Pair { left: first, right: second }
}
fungsi assemble(a: Pair, b: Pair) hasil Outer {
    kembalikan Outer { nested: Nested { first: a.left, second: b.right }, tail: a.right }
}
fungsi route(value: Pair, other: Pair) hasil Outer {
    kembalikan assemble(pair(value.left, value.right), pair(other.left, other.right))
}
fungsi route_move(value: Pair, other: Pair) hasil Outer {
    kembalikan assemble(vlih value, vlih other)
}
fungsi same(value: Pair) hasil Pair {
    kembalikan pair(value.left, value.right)
}
fungsi duplicate(value: rujukan<i32>) hasil Pair {
    kembalikan Pair { left: Slot { r: value }, right: Slot { r: value } }
}
fungsi duplicate_forward(value: rujukan<i32>) hasil Pair {
    kembalikan duplicate(value)
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(source).expect("nested summary source parses");
    compile(&program).expect("nested field, Move, Field, and Call origins remain distinct");
}

#[test]
fn strict_hir_summary_tracks_field_reassignment_after_construct() {
    let valid = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi replace(a: Pair, b: Pair, choose: bool) hasil Pair {
    ubah result: Pair = a
    jika choose {
        result.left = b.right
    } jika tidak {}
    kembalikan result
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(valid).expect("field reassignment source parses");
    compile(&program).expect("only the assigned result path changes provenance");

    let local_loop = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi bad(input: Pair, repeat: bool) hasil Pair {
    ubah owner = 1
    ubah result: Pair = input
    selama repeat {
        result.left = Slot { r: vpin owner }
        hentikan
    }
    kembalikan result
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(local_loop).expect("loop local-origin source parses");
    assert_eq!(
        compile(&program)
            .expect_err("loop-introduced local reference must not escape")
            .kode,
        "VUE-REF-025"
    );

    let local_branch = r#"
struktur Slot { r: rujukan<i32> }
struktur Pair { left: Slot, right: Slot }
fungsi bad(input: Pair, replace: bool) hasil Pair {
    ubah owner = 8
    ubah result: Pair = input
    jika replace {
        result.left = Slot { r: vpin owner }
    } jika tidak {}
    kembalikan result
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(local_branch).expect("branch local-origin source parses");
    assert_eq!(
        compile(&program)
            .expect_err("one branch introduces a local reference")
            .kode,
        "VUE-REF-025"
    );

    let nested_local = r#"
struktur Slot { r: rujukan<i32> }
struktur Inner { left: Slot, right: Slot }
struktur Outer { inner: Inner, tail: Slot }
fungsi bad(input: Outer) hasil Outer {
    ubah owner = 9
    ubah result: Outer = input
    result.inner.left = Slot { r: vpin owner }
    kembalikan result
}
fungsi utama() hasil void {}
"#;
    let program = vie_syntax::parse(nested_local).expect("nested local-origin source parses");
    assert_eq!(
        compile(&program)
            .expect_err("nested local reference must not escape through an outer Struct")
            .kode,
        "VUE-REF-025"
    );
}
