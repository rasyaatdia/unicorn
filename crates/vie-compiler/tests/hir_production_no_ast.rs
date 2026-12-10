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
