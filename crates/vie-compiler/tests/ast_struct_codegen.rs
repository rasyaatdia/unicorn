#![cfg(not(feature = "strict-hir"))]

use std::process::Command;
use vie_compiler::{build_native_ast, compile, llvm_ir_ast, perify_shadow};

#[test]
fn ast_backend_builds_and_runs_nested_struct_field_updates() {
    let source = r#"
struktur Posisi {
    x: i32,
    y: i64,
}
struktur Objek {
    posisi: Posisi,
    nilai: i32,
}
fungsi utama() hasil void {
    ubah objek: Objek = Objek {
        nilai: 7,
        posisi: Posisi { y: 9, x: 3 },
    }
    vout(objek.posisi.x)
    objek.posisi.x = 42
    objek.nilai = objek.posisi.x
    vout(objek.posisi.x)
    vout(objek.posisi.y)
    vout(objek.nilai)
}
"#;
    let program = vie_syntax::parse(source).expect("AST struct source parse");
    let module = compile(&program).expect("AST semantic and Perify pipeline");
    let llvm = llvm_ir_ast(&module).expect("AST LLVM generation");
    assert!(llvm.contains("insertvalue"));
    assert!(llvm.contains("extractvalue"));

    let output = std::env::temp_dir().join(format!("vie-ast-nested-struct-{}", std::process::id()));
    build_native_ast(&module, &output).expect("AST native link");
    let run = Command::new(&output)
        .output()
        .expect("AST native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"3\n42\n9\n42\n");
}

#[test]
fn named_struct_initializers_keep_source_evaluation_order_in_ast_and_hir() {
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
    buat data: Catatan = Catatan {
        ketiga: catat(30),
        pertama: catat(10),
        kedua: catat(20),
    }
    vout(data.pertama)
    vout(data.kedua)
    vout(data.ketiga)
}
"#;
    let program = vie_syntax::parse(source).expect("named struct source parse");
    let module = compile(&program).expect("type-check and Perify named struct initializer");
    let expected = b"30\n10\n20\n10\n20\n30\n";

    let ast_output =
        std::env::temp_dir().join(format!("vie-ast-struct-order-{}", std::process::id()));
    build_native_ast(&module, &ast_output).expect("AST native build");
    let ast_run = Command::new(&ast_output)
        .output()
        .expect("AST native execution");
    let _ = std::fs::remove_file(&ast_output);
    assert!(ast_run.status.success());
    assert_eq!(ast_run.stdout, expected);

    let hir_output =
        std::env::temp_dir().join(format!("vie-hir-struct-order-{}", std::process::id()));
    vie_compiler::build_native(&module, &hir_output).expect("HIR native build");
    let hir_run = Command::new(&hir_output)
        .output()
        .expect("HIR native execution");
    let _ = std::fs::remove_file(&hir_output);
    assert!(hir_run.status.success());
    assert_eq!(hir_run.stdout, expected);
}

#[test]
fn ast_and_hir_pass_and_return_nested_structs_by_value() {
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
    let module = compile(&program).expect("Struct parameter and result type-check");
    let expected = b"42\n9000000000\n8\n";

    let ast_output =
        std::env::temp_dir().join(format!("vie-ast-struct-abi-{}", std::process::id()));
    build_native_ast(&module, &ast_output).expect("AST Struct by-value ABI build");
    let ast_run = Command::new(&ast_output)
        .output()
        .expect("AST Struct by-value ABI execution");
    let _ = std::fs::remove_file(&ast_output);
    assert!(ast_run.status.success());
    assert_eq!(ast_run.stdout, expected);

    let hir_output =
        std::env::temp_dir().join(format!("vie-hir-struct-abi-{}", std::process::id()));
    vie_compiler::build_native(&module, &hir_output).expect("HIR Struct by-value ABI build");
    let hir_run = Command::new(&hir_output)
        .output()
        .expect("HIR Struct by-value ABI execution");
    let _ = std::fs::remove_file(&hir_output);
    assert!(hir_run.status.success());
    assert_eq!(hir_run.stdout, expected);
}

#[test]
fn ast_field_write_conflicts_with_shared_borrow_of_struct_root() {
    let source = r#"
struktur Titik { x: i32, y: i32 }
fungsi utama() hasil void {
    ubah titik: Titik = Titik { x: 1, y: 2 }
    buat pin = vpin titik
    titik.x = 3
    vout(pin.x)
}
"#;
    let program = vie_syntax::parse(source).expect("AST borrow conflict source parses");
    let error = compile(&program).expect_err("field write conflicts with root shared borrow");
    assert_eq!(error.kode, "VUE-LOAN-015");
}

#[test]
fn ast_supports_partial_field_move_sibling_access_and_reinitialization() {
    let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi jumlah(nilai: Pasangan) hasil i32 {
    kembalikan nilai.kiri + nilai.kanan
}
fungsi utama() hasil void {
    ubah pasangan: Pasangan = Pasangan { kiri: 1, kanan: 2 }
    buat kiri = vlih pasangan.kiri
    vout(kiri)
    vout(pasangan.kanan)
    pasangan.kiri = 9
    vout(pasangan.kiri)
    vout(pasangan.kanan)
    vout(jumlah(pasangan))
}
"#;
    let program = vie_syntax::parse(source).expect("partial field move source parses");
    let module =
        compile(&program).expect("sibling field remains live and moved field can be reinitialized");
    let output = std::env::temp_dir().join(format!("vie-ast-partial-move-{}", std::process::id()));
    build_native_ast(&module, &output).expect("native AST build");
    let run = Command::new(&output)
        .output()
        .expect("native AST execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"1\n2\n9\n2\n11\n");
}

#[test]
fn ast_rejects_read_of_the_moved_field_before_reinitialization() {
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
fn ast_rejects_read_of_aggregate_after_partial_field_move() {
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
    let error = compile(&program).expect_err("aggregate read must reject a partially moved Struct");
    assert_eq!(error.kode, "VUE-PERIFY-005");
}

#[test]
fn struct_function_signatures_reject_wrong_argument_and_return_types() {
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
    assert_eq!(error.kode, "VUE-TYPE-011");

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
    assert_eq!(error.kode, "VUE-TYPE-004");
}

#[test]
fn ast_perify_accepts_shared_borrows_of_sibling_fields() {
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
    compile(&program).expect("typed disjoint shared field loans pass Perify");
}

#[test]
fn ast_perify_rejects_conflicting_borrow_of_same_field() {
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
    let error = compile(&program).expect_err("shared and exclusive same field conflict");
    assert_eq!(error.kode, "VUE-LOAN-010");
}

#[test]
fn ast_perify_rejects_exclusive_borrow_of_immutable_field_owner() {
    let source = r#"
struktur Pasangan { kiri: i32, kanan: i32 }
fungsi utama() hasil void {
    buat data: Pasangan = Pasangan { kiri: 10, kanan: 20 }
    buat pin = vpinm data.kiri
    vout(pin)
}
"#;
    let program = vie_syntax::parse(source).expect("immutable field borrow source parses");
    let error = compile(&program).expect_err("exclusive borrow requires mutable root");
    assert_eq!(error.kode, "VUE-LOAN-017");
}

#[test]
fn native_exclusive_field_borrow_aliases_nested_owner_storage() {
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
    let module = compile(&program).expect("AST semantic analysis accepts field loan");
    let output = std::env::temp_dir().join(format!("vie-ast-field-alias-{}", std::process::id()));
    vie_compiler::build_native(&module, &output).expect("native field borrow build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n42\n");

    let ast_output =
        std::env::temp_dir().join(format!("vie-ast-field-alias-ast-{}", std::process::id()));
    vie_compiler::build_native_ast(&module, &ast_output)
        .expect("AST backend native field borrow build");
    let ast_run = Command::new(&ast_output)
        .output()
        .expect("AST backend execution");
    let _ = std::fs::remove_file(&ast_output);
    assert!(ast_run.status.success());
    assert_eq!(ast_run.stdout, b"41\n42\n");
}

#[test]
fn native_shared_field_reborrow_reads_the_same_owner_location() {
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
    let module = compile(&program).expect("AST accepts shared reborrow");
    type Builder = fn(&vie_compiler::IrModule, &std::path::Path) -> Result<(), String>;
    for (label, build) in [
        ("hir", vie_compiler::build_native as Builder),
        ("ast", vie_compiler::build_native_ast as Builder),
    ] {
        let output = std::env::temp_dir().join(format!(
            "vie-{label}-shared-reborrow-{}",
            std::process::id()
        ));
        build(&module, &output).expect("native shared reborrow build");
        let run = Command::new(&output).output().expect("native execution");
        let _ = std::fs::remove_file(&output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"17\n17\n");
    }
}

#[test]
fn native_nested_reborrow_restores_exclusive_parent_alias() {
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
    let module = compile(&program).expect("AST accepts nested exclusive reborrow");
    type Builder = fn(&vie_compiler::IrModule, &std::path::Path) -> Result<(), String>;
    for (label, build) in [
        ("hir", vie_compiler::build_native as Builder),
        ("ast", vie_compiler::build_native_ast as Builder),
    ] {
        let output = std::env::temp_dir().join(format!(
            "vie-{label}-nested-reborrow-{}",
            std::process::id()
        ));
        build(&module, &output).expect("native nested reborrow build");
        let run = Command::new(&output).output().expect("native execution");
        let _ = std::fs::remove_file(&output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"41\n43\n");
    }
}

#[test]
fn ast_hir_field_loan_cfg_parity_matrix() {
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
    for (index, (source, expected_accept)) in cases.into_iter().enumerate() {
        let program =
            vie_syntax::parse(source).unwrap_or_else(|error| panic!("case {index} parse: {error}"));
        let parity =
            perify_shadow(&program).unwrap_or_else(|error| panic!("case {index} shadow: {error}"));
        assert!(
            parity.mismatches.is_empty(),
            "case {index}: {:?}",
            parity.mismatches
        );
        assert_eq!(
            parity.matching_traces, parity.functions,
            "case {index} trace mismatch"
        );
        assert_eq!(
            parity.ast_accepted == parity.functions,
            expected_accept,
            "case {index} AST decision"
        );
        assert_eq!(
            parity.hir_accepted == parity.functions,
            expected_accept,
            "case {index} HIR decision"
        );
        assert_eq!(
            compile(&program).is_ok(),
            expected_accept,
            "case {index} production decision"
        );
    }
}

#[test]
fn native_exclusive_borrow_uses_nonzero_sibling_field_offset() {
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
    let module = compile(&program).expect("AST Perify accepts nonzero field");
    type Builder = fn(&vie_compiler::IrModule, &std::path::Path) -> Result<(), String>;
    for (label, build) in [
        ("hir", vie_compiler::build_native as Builder),
        ("ast", vie_compiler::build_native_ast as Builder),
    ] {
        let output =
            std::env::temp_dir().join(format!("vie-{label}-nonzero-field-{}", std::process::id()));
        build(&module, &output).expect("native build");
        let run = Command::new(&output).output().expect("native execution");
        let _ = std::fs::remove_file(&output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"5\n22\n");
    }
}

#[test]
fn native_exclusive_sibling_field_borrows_alias_disjoint_locations() {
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
    let module = compile(&program).expect("disjoint exclusive loans accepted");
    type Builder = fn(&vie_compiler::IrModule, &std::path::Path) -> Result<(), String>;
    for (label, build) in [
        ("hir", vie_compiler::build_native as Builder),
        ("ast", vie_compiler::build_native_ast as Builder),
    ] {
        let output = std::env::temp_dir().join(format!(
            "vie-{label}-exclusive-siblings-{}",
            std::process::id()
        ));
        build(&module, &output).expect("native build");
        let run = Command::new(&output).output().expect("native execution");
        let _ = std::fs::remove_file(&output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"6\n22\n");
    }
}

#[test]
fn native_mixed_shared_and_exclusive_sibling_borrows_alias_correct_locations() {
    let source = r#"
struktur Pair { left: i32, right: i32 }
fungsi utama() hasil void {
    ubah data: Pair = Pair { left: 5, right: 19 }
    buat left = vpin data.left
    ubah right = vpinm data.right
    vout(left)
    right = right + 3
    vakh right
    vakh left
    vout(data.right)
}
"#;
    let program = vie_syntax::parse(source).expect("mixed sibling loans parse");
    let module = compile(&program).expect("disjoint shared/exclusive loans accepted");
    let output = std::env::temp_dir().join(format!("vie-mixed-siblings-{}", std::process::id()));
    vie_compiler::build_native(&module, &output).expect("native mixed loan build");
    let run = Command::new(&output).output().expect("native execution");
    let _ = std::fs::remove_file(&output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"5\n22\n");
}

#[test]
fn native_nested_nonzero_field_projection_aliases_correct_location() {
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
    let module = compile(&program).expect("nested projection loan accepted");
    type Builder = fn(&vie_compiler::IrModule, &std::path::Path) -> Result<(), String>;
    for (label, build) in [
        ("hir", vie_compiler::build_native as Builder),
        ("ast", vie_compiler::build_native_ast as Builder),
    ] {
        let output =
            std::env::temp_dir().join(format!("vie-{label}-nested-offset-{}", std::process::id()));
        build(&module, &output).expect("nested projection native build");
        let run = Command::new(&output).output().expect("native execution");
        let _ = std::fs::remove_file(&output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"3\n22\n99\n");
    }
}

#[test]
fn ast_field_borrow_rejects_moved_or_conflicting_field_access() {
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
