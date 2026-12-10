#![cfg(not(feature = "strict-hir"))]

use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use vie_compiler::{build_native, build_native_ast, compile, perify_shadow};
use vie_syntax::parse;

static NOMOR_ARTEFAK: AtomicU64 = AtomicU64::new(0);

fn assert_manifest_case(
    id: &str,
    expected_decision: &str,
    expected_diagnostics: &[&str],
    observed_decision: &str,
    observed_diagnostics: &[&str],
) {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/differential/MANIFEST.toml");
    let manifest = std::fs::read_to_string(path).expect("P2.4 manifest exists");
    let marker = format!("id = \"{id}\"");
    let position = manifest
        .find(&marker)
        .unwrap_or_else(|| panic!("manifest missing {id}"));
    let start = manifest[..position]
        .rfind("[[case]]")
        .expect("case header exists");
    let end = manifest[position..]
        .find("\n[[case]]")
        .map_or(manifest.len(), |offset| position + offset);
    let record = &manifest[start..end];
    let expected_diagnostics = format!("{expected_diagnostics:?}");
    let observed_diagnostics = format!("{observed_diagnostics:?}");
    let status =
        if expected_decision == observed_decision && expected_diagnostics == observed_diagnostics {
            "VERIFIED"
        } else {
            "PARTIAL"
        };
    for field in [
        format!("expect_decision = \"{expected_decision}\""),
        format!("expect_diagnostics = {expected_diagnostics}"),
        format!("observed_decision = \"{observed_decision}\""),
        format!("observed_diagnostics = {observed_diagnostics}"),
        format!("status = \"{status}\""),
    ] {
        assert!(
            record.lines().any(|line| line == field),
            "{id}: manifest field mismatch: {field}"
        );
    }
}

fn sumber_kasus(nama: &str) -> String {
    std::fs::read_to_string(format!("tests/kasus/{nama}"))
        .unwrap_or_else(|e| panic!("gagal membaca kasus {nama}: {e}"))
}

fn jalankan_native(teks: &str) -> std::process::Output {
    let program = parse(teks).expect("parser menolak program valid");
    let ir = compile(&program).expect("analisis menolak program valid");
    let nomor = NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed);
    let keluaran =
        std::env::temp_dir().join(format!("unicorn-pipeline-{}-{nomor}", std::process::id()));
    build_native(&ir, &keluaran).expect("pembangun native gagal");
    let hasil = Command::new(&keluaran)
        .output()
        .expect("executable native tidak dapat dijalankan");
    let _ = std::fs::remove_file(&keluaran);
    assert!(
        hasil.status.success(),
        "status executable: {}",
        hasil.status
    );
    hasil
}

#[test]
fn kasus_gagal_memuat_dan_memeriksa_kode_diagnostik() {
    for (berkas, kode) in [
        ("pemakaian-setelah-pindah.un", "VUE-PERIFY-001"),
        ("gagal/write-owner-saat-dipinjam.un", "VUE-LOAN-015"),
        ("gagal/move-owner-saat-dipinjam.un", "VUE-LOAN-015"),
        ("gagal/shared-exclusive-konflik.un", "VUE-LOAN-010"),
        ("gagal/setelah-sebagian-cabang.un", "VUE-PERIFY-001"),
        ("gagal/setelah-semua-cabang.un", "VUE-PERIFY-001"),
        ("gagal/setelah-perulangan.un", "VUE-PERIFY-001"),
        ("gagal/pindah-berulang-di-loop.un", "VUE-PERIFY-001"),
        ("tipe-tidak-cocok.un", "VUE-TYPE-001"),
        ("nama-tidak-dikenal.un", "VUE-SEM-008"),
    ] {
        let teks = sumber_kasus(berkas);
        let kode_di_berkas = teks
            .lines()
            .next()
            .and_then(|baris| baris.strip_prefix("// DIAGNOSTIK: "));
        if let Some(kode_di_berkas) = kode_di_berkas {
            assert_eq!(kode_di_berkas, kode, "kontrak fixture {berkas}");
        }
        let program =
            parse(&teks).unwrap_or_else(|e| panic!("parser menolak fixture {berkas}: {e}"));
        let galat = compile(&program).expect_err(berkas);
        assert_eq!(galat.kode, kode, "diagnostik untuk {berkas}: {galat}");
    }
}

#[test]
fn kasus_lulus_semantik_branch_loop_dan_scope() {
    for berkas in [
        "lulus/cabang-tanpa-pindah.un",
        "lulus/pindah-semua-cabang.un",
        "lulus/cabang-dengan-kembali.un",
        "lulus/perulangan-tanpa-pindah.un",
        "lulus/perulangan-pindah-berhenti.un",
        "lulus/perulangan-lanjutkan.un",
        "lulus/shadow-pindah-lokal.un",
        "lulus/shared-read-resign.un",
        "lulus/exclusive-write-through.un",
        "lulus/branch-loan-scope.un",
    ] {
        let teks = sumber_kasus(berkas);
        let program = parse(&teks).unwrap_or_else(|e| panic!("parser menolak {berkas}: {e}"));
        compile(&program).unwrap_or_else(|e| panic!("Perify menolak kasus valid {berkas}: {e}"));
    }
}

#[test]
fn executable_native_mempertahankan_scope_shadowing_dan_return_branch() {
    let shadow = jalankan_native(&sumber_kasus("lulus/shadow-pindah-lokal.un"));
    assert_eq!(shadow.stdout, b"dalam\nluar\n");
    let branch = jalankan_native(&sumber_kasus("lulus/cabang-dengan-kembali.un"));
    assert_eq!(branch.stdout, b"data\n");
    let berhenti = jalankan_native(&sumber_kasus("lulus/perulangan-pindah-berhenti.un"));
    assert_eq!(berhenti.stdout, b"data\n");
    let lanjut = jalankan_native(&sumber_kasus("lulus/perulangan-lanjutkan.un"));
    assert_eq!(lanjut.stdout, b"1\n3\n4\n");
}

#[test]
fn program_valid_dilink_dan_dijalankan_native() {
    let hasil = jalankan_native(&sumber_kasus("hasil-native.un"));
    assert_eq!(hasil.stdout, b"42\n");
}

#[test]
fn borrow_surface_compiles_and_runs_natively() {
    let program = "fungsi utama() hasil void { ubah x = \"Unicorn\"; buat r = karyawan x; vout(r); resign r; ubah m = direktur x; vout(m); resign m }";
    let output = jalankan_native(program);
    assert_eq!(output.stdout, b"Unicorn\nUnicorn\n");
}

#[test]
fn hir_mempertahankan_operasi_perify_dan_native_berperilaku_sama() {
    let source = "fungsi utama() hasil void { ubah nama = \"Unicorn\"; buat baca = vpin nama; vout(baca); vakh baca; ubah edit = vpinm nama; edit = \"Perify\"; vakh edit; buat tujuan = vlih nama; vout(tujuan) }";
    let parsed = parse(source).unwrap();
    let ir = compile(&parsed).unwrap();
    let body = &ir.hir.functions[0].body.statements;
    assert!(matches!(
        body[1].kind,
        vie_compiler::HirStmtKind::Let {
            value: vie_compiler::HirExpr {
                kind: vie_compiler::HirExprKind::Borrow { mutable: false, .. },
                ..
            },
            ..
        }
    ));
    assert!(matches!(
        body[3].kind,
        vie_compiler::HirStmtKind::EndBorrow { .. }
    ));
    assert!(matches!(
        body[4].kind,
        vie_compiler::HirStmtKind::Let {
            value: vie_compiler::HirExpr {
                kind: vie_compiler::HirExprKind::Borrow { mutable: true, .. },
                ..
            },
            ..
        }
    ));
    assert!(matches!(
        body[6].kind,
        vie_compiler::HirStmtKind::EndBorrow { .. }
    ));
    assert!(matches!(
        body[7].kind,
        vie_compiler::HirStmtKind::Let {
            value: vie_compiler::HirExpr {
                kind: vie_compiler::HirExprKind::Move(_),
                ..
            },
            ..
        }
    ));
    let output = jalankan_native(source);
    assert_eq!(output.stdout, b"Unicorn\nPerify\n");
}

fn jalankan_native_backend(teks: &str, ast_backend: bool) -> std::process::Output {
    let program = parse(teks).expect("source differential valid");
    let ir = compile(&program).expect("semantic/Perify/HIR valid");
    let nomor = NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed);
    let executable =
        std::env::temp_dir().join(format!("unicorn-diff-{}-{nomor}", std::process::id()));
    if ast_backend {
        build_native_ast(&ir, &executable).expect("backend AST gagal")
    } else {
        build_native(&ir, &executable).expect("backend HIR gagal")
    }
    let output = Command::new(&executable)
        .output()
        .expect("native executable gagal dijalankan");
    let _ = std::fs::remove_file(executable);
    output
}

#[test]
fn differential_backend_ast_dan_hir_mencakup_konstruksi_codegen() {
    let programs = [
        (
            "fungsi jumlah(a: i32, b: i32) hasil i32 { kembalikan a + b } fungsi utama() hasil void { vout(jumlah(20, 22)) }",
            b"42\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { ubah angka: i64 = 3000000000; vout(-angka); vout(bukan salah); vout(1 < 2) }",
            b"-3000000000\n1\n1\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { ubah angka = 1; angka = angka + 4; jika angka == 5 { vout(angka) } jika tidak {} }",
            b"5\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { ubah i = 0; selama benar { i = i + 1; jika i == 2 { lanjutkan } jika tidak {} jika i == 4 { hentikan } jika tidak {} vout(i) } }",
            b"1\n3\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { verr(\"galat\"); vout(\"ok\") }",
            b"ok\n".as_slice(),
            b"galat\n".as_slice(),
        ),
        (
            "fungsi utama() hasil void { mtk.tambah(20, 22) hasil vout() selesai }",
            b"42\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { ubah nama = \"Unicorn\"; buat baca = vpin nama; vout(baca); vakh baca; ubah edit = vpinm nama; edit = \"Perify\"; vakh edit; buat akhir = vlih nama; vout(akhir) }",
            b"Unicorn\nPerify\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi cetak(x: teks) hasil void { vout(x) } fungsi utama() hasil void { cetak(\"fungsi\") }",
            b"fungsi\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { vout(5 - 2); vout(2 * 3); vout(9 / 2); vout(9 % 4); vout(1 != 2); vout(1 <= 2); vout(3 > 2); vout(3 >= 3); vout(benar dan bukan salah); vout(salah atau benar) }",
            b"3\n6\n4\n1\n1\n1\n1\n1\n1\n1\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { buat nama = \"luar\"; jika benar { buat nama = \"dalam\"; vout(nama) } jika tidak {} vout(nama) }",
            b"dalam\nluar\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi tandai() hasil i32 { vout(7); kembalikan 1 } fungsi utama() hasil void { ubah x = 0; x = tandai(); vout(x) }",
            b"7\n1\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi besar(x: i64) hasil i64 { kembalikan x + 3000000000 } fungsi utama() hasil void { vout(besar(3000000000)) }",
            b"6000000000\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi pilih(ya: bool) hasil teks { jika ya { kembalikan \"iya\" } jika tidak { kembalikan \"tidak\" } } fungsi utama() hasil void { vout(pilih(benar)) }",
            b"iya\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { buat luar = 1; jika benar { jika luar == 1 { vout(11) } jika tidak { vout(12) } } jika tidak {} }",
            b"11\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi utama() hasil void { ubah i = 0; selama i < 3 { ubah j = 0; selama j < 2 { j = j + 1; jika j == 1 { lanjutkan } jika tidak {} vout(j) } i = i + 1; jika i == 2 { hentikan } jika tidak {} } }",
            b"2\n2\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi naik(x: i32) hasil i32 { vout(x); kembalikan x + 1 } fungsi utama() hasil void { ubah x = 0; x = naik(4); vout(x) }",
            b"4\n5\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi gabung(a: i32, b: i32, c: i32) hasil i32 { kembalikan a + b + c } fungsi utama() hasil void { vout(gabung(2, 3, 4)) }",
            b"9\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi revisi(a: i32, b: i32) hasil i32 { a = a + 5; b = b * 2; kembalikan a + b } fungsi utama() hasil void { vout(revisi(2, 3)) }",
            b"13\n".as_slice(),
            b"".as_slice(),
        ),
        (
            "fungsi kaliDua(x: f64) hasil f64 { kembalikan x * 2.0 } fungsi utama() hasil void { buat dasar: f64 = 1.25; ubah keluaran: f64 = 3.5; keluaran = keluaran - dasar; vout(kaliDua(keluaran)); jika kaliDua(2.0) >= 3.0 { vout(-0.5) } verr(-0.25) }",
            b"4.5\n-0.5\n".as_slice(),
            b"-0.25\n".as_slice(),
        ),
    ];
    for (index, (source, expected_out, expected_err)) in programs.into_iter().enumerate() {
        let ast = jalankan_native_backend(source, true);
        let hir = jalankan_native_backend(source, false);
        assert_eq!(
            ast.status.code(),
            hir.status.code(),
            "status backend pada kasus {index}"
        );
        assert_eq!(ast.stdout, hir.stdout, "stdout backend pada kasus {index}");
        assert_eq!(ast.stderr, hir.stderr, "stderr backend pada kasus {index}");
        assert_eq!(hir.stdout, expected_out, "output kontrak kasus {index}");
        assert_eq!(hir.stderr, expected_err, "error stream kasus {index}");
    }
}

#[test]
fn perify_hir_shadow_matches_ast_oracle_for_loan_and_cfg_matrix() {
    let cases = [
        (
            "fungsi utama() hasil void { buat owner = \"x\"; buat read = vpin owner; vout(read) }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; ubah edit = vpinm owner; edit = 2; vakh edit; vout(owner) }",
            true,
        ),
        (
            "fungsi utama() hasil void { buat owner = \"x\"; buat parent = vpin owner; buat child = vpin parent; vout(child) }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; buat child = vpin parent; vout(child); vakh child; parent = 2; vakh parent }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; owner = 2 }",
            false,
        ),
        (
            "fungsi utama() hasil void { buat owner = 1; buat loan = vpin owner; buat moved = vlih owner }",
            false,
        ),
        (
            "fungsi utama() hasil void { buat value = 1; buat moved = vlih value; vout(value) }",
            false,
        ),
        (
            "fungsi utama() hasil void { buat owner = 1; buat loan = vpin owner; vakh loan; vout(loan) }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; jika benar { owner = 2 } jika tidak {} }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah again = benar; ubah owner = 1; buat loan = vpin owner; selama again { vakh loan } owner = 2 }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; jika benar { buat loan = vpin owner; vout(loan) } jika tidak {} owner = 2 }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; selama benar { buat loan = vpin owner; hentikan } owner = 2 }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; selama benar { buat loan = vpin owner; lanjutkan } }",
            true,
        ),
        (
            "fungsi done() hasil void { kembalikan } fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; done(); vakh loan; owner = 2 }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; ubah exclusive = vpinm owner; vout(owner) }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; buat child = vpin parent; vakh child; parent = 3; vakh parent; vout(owner) }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; ubah target = vpinm owner }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; vlih loan }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; vakh loan; owner = 2 }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; jika benar { buat loan = vpin owner } jika tidak { buat other = vpin owner } owner = 2 }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; selama benar { selama benar { buat loan = vpin owner; vout(loan); hentikan } hentikan } owner = 2 }",
            true,
        ),
        (
            "fungsi choose(flag: bool) hasil i32 { jika flag { kembalikan 1 } jika tidak { kembalikan 2 } } fungsi utama() hasil void { vout(choose(benar)) }",
            true,
        ),
    ];
    let mut accepted = 0;
    let mut rejected = 0;
    for (source, expected) in cases {
        let parsed = parse(source)
            .unwrap_or_else(|error| panic!("source shadow tidak valid: {source}: {error}"));
        let report = perify_shadow(&parsed)
            .unwrap_or_else(|error| panic!("shadow gagal membangun HIR: {source}: {error}"));
        assert_eq!(report.functions, parsed.functions.len());
        assert!(
            report.mismatches.is_empty(),
            "mismatch={:?}; source={source}",
            report.mismatches
        );
        assert_eq!(
            report.matching_traces, report.functions,
            "CFG/state trace source={source}"
        );
        let accepted_functions = if expected { report.functions } else { 0 };
        assert_eq!(
            report.ast_accepted, accepted_functions,
            "AST decision source={source}"
        );
        assert_eq!(
            report.hir_accepted, accepted_functions,
            "HIR decision source={source}"
        );
        assert_eq!(report.false_acceptances, 0);
        assert_eq!(report.false_rejections, 0);
        if expected {
            accepted += 1;
        } else {
            rejected += 1;
        }
    }
    assert_eq!(accepted + rejected, 22);
}

#[test]
fn hir_shadow_expanded_control_flow_and_cleanup_matrix() {
    let cases = [
        "fungsi utama() hasil void { ubah owner = 1; jika benar { jika salah { buat a = vpin owner } jika tidak { buat b = vpin owner } } jika tidak { buat c = vpin owner } owner = 2 }",
        "fungsi pilih(flag: bool) hasil i32 { ubah owner = 1; jika flag { buat loan = vpin owner; kembalikan 1 } jika tidak { kembalikan 2 } } fungsi utama() hasil void { vout(pilih(benar)) }",
        "fungsi utama() hasil void { ubah go = benar; selama go { jika benar { lanjutkan } jika tidak { jika salah { lanjutkan } jika tidak { hentikan } } } }",
        "fungsi utama() hasil void { ubah go = benar; selama go { selama go { jika benar { hentikan } jika tidak { lanjutkan } } lanjutkan } }",
        "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; jika benar { buat child = vpin parent; vout(child) } jika tidak {} parent = 2; vakh parent; vout(owner) }",
        "fungsi utama() hasil void { ubah owner = 1; buat a = vpin owner; buat b = vpin owner; vout(a); vout(b); vakh a; vakh b; ubah c = vpinm owner; vakh c }",
        "fungsi utama() hasil void { ubah owner = 1; jika benar { buat moved = vlih owner } jika tidak {} vout(owner) }",
        "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; jika benar { vakh loan } jika tidak {} owner = 2 }",
        "fungsi utama() hasil void { ubah owner = 1; buat loan = vpin owner; jika benar { vakh loan } jika tidak { vakh loan } owner = 2 }",
        "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; jika benar { buat child = vpin parent; selama benar { hentikan } vout(child) } jika tidak {} vakh parent; vout(owner) }",
    ];
    let mut functions = 0;
    for source in cases {
        let parsed = parse(source)
            .unwrap_or_else(|error| panic!("source expanded invalid: {source}: {error}"));
        let report = perify_shadow(&parsed)
            .unwrap_or_else(|error| panic!("shadow build failed: {source}: {error}"));
        functions += report.functions;
        assert!(
            report.mismatches.is_empty(),
            "mismatch={:?}; source={source}",
            report.mismatches
        );
        assert_eq!(
            report.matching_traces, report.functions,
            "state mismatch: {source}"
        );
        assert_eq!(
            report.ast_accepted, report.hir_accepted,
            "decision mismatch: {source}"
        );
        assert_eq!(report.false_acceptances + report.false_rejections, 0);
    }
    assert_eq!(functions, 11);
}

#[test]
fn hir_shadow_multi_owner_cleanup_and_binding_identity_matrix() {
    let cases = [
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; buat readA = vpin ownerA; buat readB = vpin ownerB; vout(readA); vout(readB); vakh readA; vakh readB; ownerA = 3; ownerB = 4 }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah editA = vpinm ownerA; ubah editB = vpinm ownerB; editA = 3; editB = 4; vakh editA; vakh editB; vout(ownerA); vout(ownerB) }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; buat a1 = vpin ownerA; buat a2 = vpin ownerA; buat b1 = vpin ownerB; vout(a1); vout(a2); vout(b1); vakh a2; vakh a1; vakh b1; ownerA = 5; ownerB = 6 }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah parentA = vpinm ownerA; ubah parentB = vpinm ownerB; jika benar { buat childA = vpin parentA; vout(childA) } jika tidak {} parentA = 3; vakh parentA; parentB = 4; vakh parentB }",
        "fungsi utama() hasil void { ubah ownerA = 1; buat ownerB = 2; buat loanA = vpin ownerA; buat movedB = vlih ownerB; vout(loanA); vakh loanA }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah loanA = vpinm ownerA; vout(ownerB); vout(ownerA); vakh loanA }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; jika benar { buat loanA = vpin ownerA; buat loanB = vpin ownerB; vout(loanA); vout(loanB) } jika tidak { buat loanB2 = vpin ownerB; buat loanA2 = vpin ownerA; vout(loanB2); vout(loanA2) } ownerA = 3; ownerB = 4 }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; jika benar { ubah parentA = vpinm ownerA; buat parentB = vpin ownerB; jika benar { buat childA = vpin parentA; vout(childA) } jika tidak {} vakh parentA; vakh parentB } jika tidak {} ownerA = 5; ownerB = 6 }",
        "fungsi choose(flag: bool) hasil i32 { ubah ownerA = 1; ubah ownerB = 2; buat loanA = vpin ownerA; buat loanB = vpin ownerB; jika flag { kembalikan ownerA } jika tidak { kembalikan ownerB } } fungsi utama() hasil void { vout(choose(benar)) }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah again = benar; selama again { buat loanA = vpin ownerA; buat loanB = vpin ownerB; jika benar { lanjutkan } jika tidak { hentikan } } ownerA = 7; ownerB = 8 }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah parentA = vpinm ownerA; buat sharedB = vpin ownerB; buat childA = vpin parentA; vakh childA; parentA = 9; vakh parentA; vakh sharedB; ownerB = 10 }",
    ];
    let mut functions = 0;
    for source in cases {
        let parsed = parse(source)
            .unwrap_or_else(|error| panic!("multi-owner source invalid: {error}: {source}"));
        let report = perify_shadow(&parsed)
            .unwrap_or_else(|error| panic!("multi-owner HIR verify failed: {error}: {source}"));
        functions += report.functions;
        assert!(
            report.mismatches.is_empty(),
            "mismatch={:?}; source={source}",
            report.mismatches
        );
        assert_eq!(
            report.matching_traces, report.functions,
            "binding/loan/state mismatch: {source}"
        );
        assert_eq!(
            report.ast_accepted, report.hir_accepted,
            "acceptance mismatch: {source}"
        );
        assert_eq!(report.false_acceptances + report.false_rejections, 0);
    }
    assert_eq!(functions, 12);
}

#[test]
fn hir_lowering_assigns_explicit_loan_ids_to_borrower_bindings() {
    let parsed = parse("fungsi utama() hasil void { ubah owner = 1; buat first = vpin owner; buat second = vpin owner; vakh first; vakh second }").unwrap();
    let ir = compile(&parsed).unwrap();
    let loans = ir.hir.functions[0]
        .body
        .statements
        .iter()
        .filter_map(|statement| {
            if let vie_compiler::HirStmtKind::Let { binding, .. } = &statement.kind {
                binding.loan_id
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert_eq!(loans, vec![0, 1]);

    let mut malformed = compile(&parsed).unwrap();
    let borrower = malformed.hir.functions[0]
        .body
        .statements
        .iter_mut()
        .find_map(|statement| {
            if let vie_compiler::HirStmtKind::Let { binding, .. } = &mut statement.kind
                && binding.loan_id.is_some()
            {
                binding.loan_id = None;
                return Some(statement.span);
            }
            None
        })
        .unwrap();
    assert_eq!(
        vie_compiler::hir::verify(&malformed.hir).unwrap_err().kode,
        "VUE-HIR-038"
    );
    assert!(borrower.baris > 0);
}

#[test]
fn llvm_codegen_hir_tidak_membaca_ast_adapter() {
    let parsed = parse("fungsi utama() hasil void { vout(40 + 2) }").unwrap();
    let mut ir = compile(&parsed).unwrap();
    ir.functions[0].source.body.clear();
    let generated = vie_compiler::llvm_ir(&ir).expect("codegen HIR tidak memakai AST adapter");
    assert!(generated.contains("i32 42"));
    assert_eq!(
        vie_compiler::llvm_ir_ast(&ir).unwrap_err().kode,
        "VUE-IR-005"
    );
}

#[test]
fn native_parameter_binding_mutability_and_assignment() {
    // Grammar Param tidak punya penanda immutable/mutable; parameter bersifat mutable
    // menurut semantic analysis. Kasus pertama memastikan parameter tak diubah tetap normal.
    for (source, expected) in [
        (
            "fungsi bacaNilai(x: i32) hasil i32 { kembalikan x } fungsi utama() hasil void { vout(bacaNilai(8)) }",
            b"8\n".as_slice(),
        ),
        (
            "fungsi revisi(x: i32) hasil i32 { x = x + 2; kembalikan x } fungsi utama() hasil void { vout(revisi(8)) }",
            b"10\n".as_slice(),
        ),
        (
            "fungsi revisi(a: i32, b: i32, c: i32) hasil i32 { a = a + 1; b = b + 2; c = c + 3; kembalikan a + b + c } fungsi utama() hasil void { vout(revisi(10, 20, 30)) }",
            b"66\n".as_slice(),
        ),
    ] {
        assert_eq!(jalankan_native(source).stdout, expected);
    }
}

#[test]
fn borrowing_an_owner_after_move_is_rejected_in_ast_and_hir() {
    let source = r#"
fungsi utama() hasil void {
    ubah owner = 7
    buat relocated = vlih owner
    buat borrower = vpin owner
    vout(borrower)
}
"#;
    let program = vie_syntax::parse(source).expect("program valid secara sintaks");
    let error = crate::compile(&program).expect_err("owner moved cannot be borrowed");
    assert_eq!(error.kode, "VUE-PERIFY-001");
    assert!(error.pesan.contains("sudah dipindahkan"), "{error}");
    let report = crate::perify_shadow(&program).expect("HIR shadow lowers");
    assert_eq!(report.false_acceptances, 0);
    assert_eq!(report.false_rejections, 0);
    assert!(report.mismatches.is_empty(), "{:?}", report.mismatches);
}

#[test]
fn loan_conflicts_are_rejected_by_cfg_dataflow() {
    for (source, code) in [
        (
            "fungsi utama() hasil void { ubah nama = \"Unicorn\"; buat baca = karyawan nama; nama = \"Baru\" }",
            "VUE-LOAN-015",
        ),
        (
            "fungsi utama() hasil void { buat nama = \"Unicorn\"; buat baca = karyawan nama; buat hilang = akuisisi nama }",
            "VUE-LOAN-015",
        ),
        (
            "fungsi utama() hasil void { ubah nama = \"Unicorn\"; ubah tulis = direktur nama; buat baca = karyawan nama }",
            "VUE-LOAN-010",
        ),
        (
            "fungsi utama() hasil void { buat nama = \"Unicorn\"; buat baca = karyawan nama; resign baca; vout(baca) }",
            "VUE-LOAN-012",
        ),
        (
            "fungsi utama() hasil void { ubah nama = 1; ubah baca = karyawan nama; baca = 2 }",
            "VUE-LOAN-013",
        ),
        (
            "fungsi utama() hasil void { ubah nama = 1; ubah tulis = direktur nama; vout(nama) }",
            "VUE-LOAN-015",
        ),
        (
            "fungsi utama() hasil void { ubah nama = \"Unicorn\"; buat baca = karyawan nama; jika benar { nama = \"Baru\" } jika tidak {} }",
            "VUE-LOAN-015",
        ),
    ] {
        let parsed = parse(source).expect("source conflict harus parse");
        let error = compile(&parsed).expect_err("konflik loan harus ditolak");
        assert_eq!(
            error.kode, code,
            "source={source}; diagnostik aktual: {error}"
        );
        assert!(
            error.baris > 0 && error.kolom > 0,
            "diagnostic harus memiliki lokasi: {error}"
        );
    }
}

#[test]
fn loan_can_end_before_owner_access_and_loop_local_loan_is_closed() {
    for source in [
        "fungsi utama() hasil void { ubah nama = \"Unicorn\"; buat baca = karyawan nama; vout(baca); resign baca; nama = \"Baru\"; vout(nama) }",
        "fungsi utama() hasil void { ubah nama = \"Unicorn\"; selama benar { buat baca = karyawan nama; vout(baca); hentikan } nama = \"Baru\" }",
        "fungsi utama() hasil void { ubah nama = \"Unicorn\"; buat baca = karyawan nama; kembalikan }",
    ] {
        let parsed = parse(source).expect("source pass harus parse");
        compile(&parsed).unwrap_or_else(|error| panic!("source borrow valid ditolak: {error}"));
    }
}

#[test]
fn loan_branch_and_loop_fixed_point_cases() {
    for (source, code) in [
        (
            "fungsi utama() hasil void { ubah nama = \"u\"; buat baca = karyawan nama; jika benar { resign baca } jika tidak {} nama = \"v\" }",
            "VUE-LOAN-015",
        ),
        (
            "fungsi utama() hasil void { buat lagi = benar; ubah nama = \"u\"; buat baca = karyawan nama; selama lagi { resign baca } nama = \"v\" }",
            "VUE-LOAN-011",
        ),
    ] {
        let parsed = parse(source).expect("source harus parse");
        let error = compile(&parsed).expect_err("loan flow konfliktual harus ditolak");
        assert_eq!(
            error.kode, code,
            "source={source}; diagnostik aktual: {error}"
        );
        assert!(
            error.baris > 0 && error.kolom > 0,
            "diagnostic harus memiliki lokasi: {error}"
        );
    }

    let both_paths_end = parse("fungsi utama() hasil void { ubah nama = \"u\"; jika benar { buat a = karyawan nama } jika tidak { buat b = karyawan nama } nama = \"v\" }").unwrap();
    compile(&both_paths_end).expect("loan lokal berakhir pada kedua lexical scope branch");
    let loop_local = parse("fungsi utama() hasil void { buat lagi = benar; ubah nama = \"u\"; selama lagi { buat baca = karyawan nama; lanjutkan } }").unwrap();
    compile(&loop_local).expect("loan lokal berakhir sebelum back-edge loop");
    let one_branch = parse(&sumber_kasus("lulus/branch-loan-scope.un")).unwrap();
    compile(&one_branch).expect("loan lokal berakhir saat keluar branch");
}

#[test]
fn reborrow_parent_suspension_and_native_exclusive_alias() {
    let invalid_parent_read = parse("fungsi utama() hasil void { ubah owner = 1; ubah parent = direktur owner; buat child = karyawan parent; vout(parent); resign child; resign parent }").unwrap();
    assert_eq!(
        compile(&invalid_parent_read).unwrap_err().kode,
        "VUE-LOAN-020"
    );
    let invalid_parent_end = parse("fungsi utama() hasil void { ubah owner = 1; ubah parent = direktur owner; buat child = karyawan parent; resign parent; resign child }").unwrap();
    assert_eq!(
        compile(&invalid_parent_end).unwrap_err().kode,
        "VUE-LOAN-019"
    );

    let valid = "fungsi utama() hasil void { ubah owner = 1; ubah parent = direktur owner; buat child = karyawan parent; vout(child); resign child; parent = 7; resign parent; vout(owner) }";
    let output = jalankan_native(valid);
    assert_eq!(output.stdout, b"1\n7\n");

    let write_through_exclusive = "fungsi utama() hasil void { ubah owner = 1; ubah ref = direktur owner; ref = 2; resign ref; vout(owner) }";
    let output = jalankan_native(write_through_exclusive);
    assert_eq!(output.stdout, b"2\n");
}

#[test]
fn function_fallthrough_implicitly_ends_top_level_borrow() {
    let source =
        "fungsi utama() hasil void { buat owner = \"root\"; buat loan = vpin owner; vout(loan) }";
    let output = jalankan_native(source);
    assert_eq!(output.stdout, b"root\n");
    let report = perify_shadow(&parse(source).unwrap()).unwrap();
    assert!(report.mismatches.is_empty(), "{:?}", report.mismatches);
    assert_eq!(report.functions, 1);
    assert_eq!(report.matching_traces, 1);
}

#[test]
fn nested_scope_cleanup_ends_reborrow_child_before_parent() {
    let source = "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; jika benar { buat child = vpin parent; vout(child) } parent = 2; vakh parent; vout(owner) }";
    let output = jalankan_native(source);
    assert_eq!(output.stdout, b"1\n2\n");
}

#[test]
fn shared_parent_and_shared_child_allow_reading_both_borrowers() {
    let source = "fungsi utama() hasil void { buat owner = \"data\"; buat parent = karyawan owner; buat child = karyawan parent; vout(parent); vout(child) }";
    let output = jalankan_native(source);
    assert_eq!(output.stdout, b"data\ndata\n");
}

#[test]
fn shared_loans_coexist_and_exclusive_reborrow_restores_parent() {
    let multiple_shared = "fungsi utama() hasil void { ubah nama = \"ok\"; buat a = karyawan nama; buat b = karyawan nama; vout(a); vout(b); resign a; resign b; nama = \"akhir\" }";
    compile(&parse(multiple_shared).unwrap()).expect("shared loan dapat berdampingan");

    let exclusive_child = "fungsi utama() hasil void { ubah owner = 1; ubah parent = direktur owner; ubah child = direktur parent; child = 4; resign child; parent = 5; resign parent; vout(owner) }";
    let output = jalankan_native(exclusive_child);
    assert_eq!(output.stdout, b"5\n");
}

#[test]
fn p24_reborrow_parent_state_and_borrowing_matrix() {
    let cases = [
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; buat b = karyawan o }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; ubah b = direktur o }",
            Some("VUE-LOAN-010"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan o }",
            Some("VUE-LOAN-010"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; ubah b = direktur o }",
            Some("VUE-LOAN-010"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; vout(o) }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; vout(o) }",
            Some("VUE-LOAN-015"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; o = 2 }",
            Some("VUE-LOAN-015"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat x = akuisisi o }",
            Some("VUE-LOAN-015"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; vout(a); resign a; o = 2 }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan a; vout(a) }",
            Some("VUE-LOAN-020"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan a; resign a }",
            Some("VUE-LOAN-019"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; resign a; buat b = karyawan a; vout(b) }",
            Some("VUE-LOAN-021"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan a; buat c = karyawan a }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; jika benar { resign a } jika tidak {} buat c = karyawan a }",
            Some("VUE-LOAN-021"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan a; vout(b); resign b; a = 3; resign a }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan a; buat c = karyawan a; resign b; vout(a) }",
            Some("VUE-LOAN-020"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; buat b = karyawan a; buat c = karyawan a; resign b; resign c; a = 4; resign a }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; ubah b = direktur a }",
            Some("VUE-LOAN-017"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah a = direktur o; ubah b = direktur a; ubah c = direktur b; c = 4; resign c; resign b; resign a }",
            None,
        ),
    ];
    let mut compared = 0;
    for (case_index, (source, expected)) in cases.into_iter().enumerate() {
        let program =
            parse(source).unwrap_or_else(|error| panic!("parse failed: {error}; {source}"));
        let actual = compile(&program).err().map(|error| error.kode);
        let case_id = format!("DIFF-PIPE-{:03}", case_index + 1);
        let expected_decision = if expected.is_some() {
            "reject"
        } else {
            "accept"
        };
        let expected_diagnostics = expected.iter().copied().collect::<Vec<_>>();
        let observed_decision = if actual.is_some() { "reject" } else { "accept" };
        let observed_diagnostics = actual.iter().copied().collect::<Vec<_>>();
        assert_manifest_case(
            &case_id,
            expected_decision,
            &expected_diagnostics,
            observed_decision,
            &observed_diagnostics,
        );
        assert_eq!(actual, expected, "{case_id}; source={source}");
        compared += 1;
    }
    assert_eq!(compared, 19);
}

#[test]
fn p24_scope_and_control_flow_cleanup_matrix() {
    let cases = [
        (
            "fungsi utama() hasil void { ubah o = 1; jika benar { buat r = karyawan o } jika tidak { buat s = karyawan o } o = 2 }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; jika benar { buat r = karyawan o } o = 2 }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat r = karyawan o; jika benar { resign r } o = 2 }",
            Some("VUE-LOAN-015"),
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat r = karyawan o; kembalikan }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; selama benar { jika benar { buat r = karyawan o; hentikan } jika tidak { hentikan } } o = 2 }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; selama benar { buat r = karyawan o; lanjutkan } o = 2 }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat p = karyawan o; jika benar { buat c = karyawan p; vout(c) } vout(p) }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; ubah p = direktur o; ubah c = direktur p; kembalikan }",
            None,
        ),
        (
            "fungsi utama() hasil void { ubah o = 1; buat a = karyawan o; buat b = karyawan o; vout(a); vout(b); resign a; resign b; o = 2 }",
            None,
        ),
    ];
    let mut compared = 0;
    for (case_index, (source, expected)) in cases.into_iter().enumerate() {
        let program =
            parse(source).unwrap_or_else(|error| panic!("parse failed: {error}; {source}"));
        let actual = compile(&program).err().map(|error| error.kode);
        let case_id = format!("DIFF-CLEAN-{:03}", case_index + 1);
        let expected_decision = if expected.is_some() {
            "reject"
        } else {
            "accept"
        };
        let expected_diagnostics = expected.iter().copied().collect::<Vec<_>>();
        let observed_decision = if actual.is_some() { "reject" } else { "accept" };
        let observed_diagnostics = actual.iter().copied().collect::<Vec<_>>();
        assert_manifest_case(
            &case_id,
            expected_decision,
            &expected_diagnostics,
            observed_decision,
            &observed_diagnostics,
        );
        assert_eq!(actual, expected, "{case_id}; source={source}");
        compared += 1;
    }
    assert_eq!(compared, 9);
}

#[test]
fn hir_shadow_supported_statement_expression_feature_matrix() {
    let sources = [
        "masukan <mtk> fungsi id(x: i32) hasil i32 { kembalikan -x } fungsi utama() hasil void { ubah owner = 1; buat read = vpin owner; verr(!salah); vout(id(owner)); mtk.tambah(1, 2) hasil vout() selesai vakh read }",
        "fungsi utama() hasil void { ubah owner = 1; buat read = vpin owner; ubah again = benar; jika again { vout(read) } jika tidak { verr(read) } selama again { jika salah { lanjutkan } jika tidak { hentikan } } vakh read }",
        "fungsi value(flag: bool) hasil i32 { ubah owner = 1; buat read = vpin owner; jika flag { kembalikan owner } jika tidak { kembalikan owner } } fungsi utama() hasil void { vout(value(benar)) }",
    ];
    let mut programs = 0;
    let mut functions = 0;
    for source in sources {
        let program = parse(source)
            .unwrap_or_else(|error| panic!("feature source invalid: {error}: {source}"));
        let report = perify_shadow(&program)
            .unwrap_or_else(|error| panic!("feature shadow failed: {error}: {source}"));
        programs += 1;
        functions += report.functions;
        assert!(
            report.mismatches.is_empty(),
            "{:?}; source={source}",
            report.mismatches
        );
        assert_eq!(report.matching_traces, report.functions, "source={source}");
        assert_eq!(report.ast_accepted, report.hir_accepted, "source={source}");
        assert_eq!(report.false_acceptances + report.false_rejections, 0);
    }
    assert_eq!((programs, functions), (3, 5));
}

#[test]
fn hir_shadow_cleanup_ownership_multibinding_differential_matrix() {
    let cases = [
        "fungsi choose(flag: bool) hasil i32 { ubah ownerA = 1; ubah ownerB = 2; jika flag { jika benar { buat readA = vpin ownerA; vout(readA); kembalikan ownerA } } vout(ownerB); kembalikan ownerB } fungsi utama() hasil void { vout(choose(benar)) }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah again = benar; selama again { buat readA = vpin ownerA; buat readB = vpin ownerB; jika benar { hentikan } jika tidak { lanjutkan } } vout(ownerA); vout(ownerB) }",
        "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; jika benar { buat readA = vpin ownerA; vout(readA) } jika tidak { buat readB = vpin ownerB; vout(readB) } ownerA = 3; ownerB = 4 }",
        "fungsi utama() hasil void { ubah owner = 1; ubah root = vpinm owner; jika benar { buat child = vpin root; jika benar { buat grandchild = vpin child; vout(grandchild) } vout(child) } vakh root; owner = 5 }",
    ];
    let mut programs = 0;
    let mut functions = 0;
    for source in cases {
        let parsed =
            parse(source).unwrap_or_else(|e| panic!("cleanup source invalid: {e}: {source}"));
        let report = perify_shadow(&parsed)
            .unwrap_or_else(|e| panic!("shadow verify failed: {e}: {source}"));
        programs += 1;
        functions += report.functions;
        assert!(
            report.mismatches.is_empty(),
            "{:?}; source={source}",
            report.mismatches
        );
        assert_eq!(
            report.matching_traces, report.functions,
            "trace mismatch: {source}"
        );
        assert_eq!(
            report.ast_accepted, report.hir_accepted,
            "decision mismatch: {source}"
        );
        assert_eq!(report.false_acceptances + report.false_rejections, 0);
    }
    assert_eq!((programs, functions), (4, 5));
}

#[test]
fn hir_shadow_place_conflict_and_reborrow_source_matrix() {
    let cases = [
        (
            "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; ubah loanA = vpinm ownerA; ubah loanB = vpinm ownerB; loanA = 3; loanB = 4; vakh loanA; vakh loanB }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = \"data\"; buat first = vpin owner; buat second = vpin owner; vout(first); vout(second); vakh first; vakh second; owner = \"done\" }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; buat shared = vpin owner; ubah exclusive = vpinm owner; vakh shared; vakh exclusive }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; buat child = vpin parent; vout(parent); vakh child; vakh parent }",
            false,
        ),
        (
            "fungsi utama() hasil void { ubah ownerA = 1; ubah ownerB = 2; buat readA = vpin ownerA; buat movedB = vlih ownerB; vout(readA); vakh readA }",
            true,
        ),
        (
            "fungsi utama() hasil void { ubah owner = 1; ubah parent = vpinm owner; buat child = vpin parent; vout(child); vakh child; parent = 7; vakh parent; owner = 9 }",
            true,
        ),
    ];
    let mut functions = 0;
    for (source, expected_accept) in cases {
        let parsed = parse(source)
            .unwrap_or_else(|e| panic!("place/reborrow source invalid: {e}: {source}"));
        let report = perify_shadow(&parsed)
            .unwrap_or_else(|e| panic!("shadow verifier failed: {e}: {source}"));
        functions += report.functions;
        assert!(
            report.mismatches.is_empty(),
            "{:?}; source={source}",
            report.mismatches
        );
        assert_eq!(
            report.ast_accepted,
            usize::from(expected_accept),
            "AST result drift: {source}"
        );
        assert_eq!(
            report.hir_accepted,
            usize::from(expected_accept),
            "HIR result drift: {source}"
        );
        assert_eq!(report.false_acceptances + report.false_rejections, 0);
        assert_eq!(
            report.matching_traces, report.functions,
            "CFG/state trace mismatch: {source}"
        );
    }
    assert_eq!(functions, 6);
}

#[test]
fn unicode_character_values_roundtrip_through_ast_hir_and_native_utf8_output() {
    let program = parse(include_str!("../../../contoh/karakter.un"))
        .expect("checked-in character example syntax");
    let module = compile(&program).expect("character semantic/HIR pipeline");
    let mut outputs = Vec::new();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-character-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native character codegen");
        let result = Command::new(&output)
            .output()
            .expect("run character program");
        let _ = std::fs::remove_file(output);
        assert!(result.status.success());
        outputs.push((result.stdout, result.stderr));
    }
    assert_eq!(outputs[0].0, "A\né\n界\n🙂\n1\n".as_bytes());
    assert_eq!(outputs[0].1, "🙂\n".as_bytes());
    assert_eq!(
        outputs[0], outputs[1],
        "AST and HIR native output must match"
    );
}

#[test]
fn character_type_rejects_integer_implicit_conversion() {
    let program = parse("fungsi utama() hasil void { buat c: karakter = 65 }").unwrap();
    assert_eq!(compile(&program).unwrap_err().kode, "VUE-TYPE-001");
}

#[test]
fn assertion_builtin_traps_on_failure_and_keeps_ast_hir_native_behavior_equal() {
    let good = parse("fungsi kondisi() hasil bool { vout(7); kembalikan 40 + 2 == 42 } fungsi utama() hasil void { pastikan(kondisi()); vout(42) }").unwrap();
    let module = compile(&good).expect("valid assertion condition");
    let mut success_outputs = Vec::new();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-assert-ok-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let result = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(result.status.success());
        success_outputs.push(result.stdout);
    }
    assert_eq!(success_outputs, [b"7\n42\n".to_vec(), b"7\n42\n".to_vec()]);

    let bad = parse("fungsi utama() hasil void { pastikan(1 == 2) }").unwrap();
    let module = compile(&bad).expect("assertions are checked at runtime");
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-assert-fail-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let result = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(!result.status.success(), "failed assertion must trap");
    }
}

#[test]
fn assertion_builtin_requires_one_boolean_argument() {
    for source in [
        "fungsi utama() hasil void { pastikan() }",
        "fungsi utama() hasil void { pastikan(1) }",
        "fungsi utama() hasil void { pastikan(benar, salah) }",
        "fungsi pastikan(b: bool) hasil void {} fungsi utama() hasil void {}",
    ] {
        assert!(compile(&parse(source).unwrap()).is_err(), "{source}");
    }
}
