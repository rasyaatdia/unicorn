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

#[test]
fn reference_type_internal_model_distinguishes_kind_referent_and_region() {
    use vie_syntax::{ReferenceKind, RegionId, Type};
    let shared = Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(3),
    };
    let exclusive = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(3),
    };
    let other_referent = Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I64),
        region: RegionId(3),
    };
    assert_ne!(shared, exclusive);
    assert_ne!(shared, other_referent);
    assert_eq!(
        shared,
        Type::Reference {
            kind: ReferenceKind::Shared,
            referent: Box::new(Type::I32),
            region: RegionId(3),
        }
    );
}

#[test]
fn reference_signature_and_struct_storage_are_rejected_before_codegen() {
    use vie_syntax::{ReferenceKind, RegionId, Type};
    let reference = Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0),
    };

    let mut parameter =
        parse("fungsi baca(x: i32) hasil i32 { kembalikan x } fungsi utama() hasil void {}")
            .unwrap();
    parameter.functions[0].params[0].ty = reference.clone();
    assert_eq!(compile(&parameter).unwrap_err().kode, "VUE-REF-015");

    let mut result =
        parse("fungsi baca() hasil i32 { kembalikan 1 } fungsi utama() hasil void {}").unwrap();
    result.functions[0].result = reference.clone();
    assert_eq!(compile(&result).unwrap_err().kode, "VUE-REF-018");

    let mut nested_ref_field =
        parse("struktur Simpan { nilai: i32 } fungsi utama() hasil void {}").unwrap();
    nested_ref_field.structs[0].fields[0].ty = Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(reference.clone()),
        region: RegionId(0),
    };
    assert_eq!(compile(&nested_ref_field).unwrap_err().kode, "VUE-REF-021");

    let mut escaping_struct =
        parse("struktur Simpan { nilai: i32 } fungsi buat_s() hasil Simpan { ubah x = 1; kembalikan Simpan { nilai: x } } fungsi utama() hasil void {}").unwrap();
    escaping_struct.structs[0].fields[0].ty = reference;
    assert_eq!(compile(&escaping_struct).unwrap_err().kode, "VUE-REF-025");
}

#[test]
fn parser_accepts_public_reference_types_and_dereference_syntax() {
    use vie_syntax::{Expr, Stmt, Type, UnaryOp};
    let program = parse("fungsi baca(x: rujukan<i32>) hasil void { vout(*x) }").unwrap();
    assert!(matches!(
        program.functions[0].params[0].ty,
        Type::Reference {
            kind: vie_syntax::ReferenceKind::Shared,
            ..
        }
    ));
    assert!(matches!(
        program.functions[0].body[0],
        Stmt::Print(
            Expr::Unary {
                op: UnaryOp::Deref,
                ..
            },
            _
        )
    ));
}

fn local_reference_program(
    kind: vie_syntax::ReferenceKind,
    exclusive_write: bool,
) -> vie_syntax::Program {
    use vie_syntax::{Expr, RegionId, Stmt, Type, UnaryOp};
    let source = if exclusive_write {
        let borrow = if kind == vie_syntax::ReferenceKind::Exclusive {
            "vpinm"
        } else {
            "vpin"
        };
        format!(
            "fungsi utama() hasil void {{ ubah x = 41; ubah r = {borrow} x; r = 42; vakh r; vout(x) }}"
        )
    } else {
        "fungsi utama() hasil void { ubah x = 41; buat r = vpin x; vout(r) }".to_owned()
    };
    let mut program = parse(&source).unwrap();
    let function = &mut program.functions[0];
    let Stmt::Let { ty, .. } = &mut function.body[1] else {
        panic!("reference let");
    };
    *ty = Some(Type::Reference {
        kind,
        referent: Box::new(Type::I32),
        region: RegionId(777),
    });
    if !exclusive_write {
        let print_index = function
            .body
            .iter()
            .position(|stmt| matches!(stmt, Stmt::Print(..)))
            .unwrap();
        let Stmt::Print(value, span) = &mut function.body[print_index] else {
            unreachable!()
        };
        *value = Expr::Unary {
            op: UnaryOp::Deref,
            value: Box::new(Expr::Name("r".into(), *span)),
            span: *span,
        };
    }
    program
}

#[test]
fn ast_hir_local_shared_reference_dereference_reads_same_native_place() {
    let program = local_reference_program(vie_syntax::ReferenceKind::Shared, false);
    let module = compile(&program).expect("AST and HIR accept a typed shared local reference");
    let shadow = perify_shadow(&program).expect("AST/HIR Perify parity");
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    let mut outputs = Vec::new();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-local-ref-shared-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native reference build");
        let result = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(result.status.success());
        outputs.push(result.stdout);
    }
    assert_eq!(outputs, [b"41\n".to_vec(), b"41\n".to_vec()]);
}

#[test]
fn ast_hir_exclusive_reference_write_is_visible_after_loan_end() {
    let program = local_reference_program(vie_syntax::ReferenceKind::Exclusive, true);
    let module = compile(&program).expect("exclusive local reference write is sound");
    let shadow = perify_shadow(&program).expect("AST/HIR Perify parity");
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    let mut outputs = Vec::new();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-local-ref-exclusive-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native reference build");
        let result = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(result.status.success());
        outputs.push(result.stdout);
    }
    assert_eq!(outputs, [b"42\n".to_vec(), b"42\n".to_vec()]);
}

#[test]
fn ast_reference_kind_and_referent_must_match_borrow_origin() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let mut wrong_kind =
        parse("fungsi utama() hasil void { ubah x = 1; buat r = vpin x } ").unwrap();
    let Stmt::Let { ty, .. } = &mut wrong_kind.functions[0].body[1] else {
        panic!("let");
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(1),
    });
    assert_eq!(compile(&wrong_kind).unwrap_err().kode, "VUE-REF-007");

    let mut wrong_referent =
        parse("fungsi utama() hasil void { ubah x = 1; buat r = vpin x } ").unwrap();
    let Stmt::Let { ty, .. } = &mut wrong_referent.functions[0].body[1] else {
        panic!("let");
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I64),
        region: RegionId(1),
    });
    assert_eq!(compile(&wrong_referent).unwrap_err().kode, "VUE-REF-007");
}

#[test]
fn ast_rejects_write_through_shared_reference() {
    let program = local_reference_program(vie_syntax::ReferenceKind::Shared, true);
    assert_eq!(compile(&program).unwrap_err().kode, "VUE-REF-011");
}

#[test]
fn local_reference_use_after_vakh_is_rejected_by_ast_and_hir_perify() {
    use vie_syntax::{Expr, ReferenceKind, RegionId, Stmt, Type, UnaryOp};
    let mut program =
        parse("fungsi utama() hasil void { ubah x = 41; buat r = vpin x; vout(r) }").unwrap();
    let function = &mut program.functions[0];
    let Stmt::Let { ty, .. } = &mut function.body[1] else {
        panic!("reference let");
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(12),
    });
    function.body.insert(
        2,
        Stmt::EndBorrow {
            name: "r".into(),
            span: Default::default(),
        },
    );
    let Stmt::Print(value, span) = &mut function.body[3] else {
        panic!("print");
    };
    *value = Expr::Unary {
        op: UnaryOp::Deref,
        value: Box::new(Expr::Name("r".into(), *span)),
        span: *span,
    };
    let error = compile(&program).expect_err("Perify must reject use after explicit loan end");
    assert!(
        error.kode.starts_with("VUE-LOAN-") || error.kode.starts_with("VUE-PERIFY-"),
        "{}",
        error.kode
    );
    let shadow = perify_shadow(&program).expect("both analyzers produce a decision");
    assert_eq!(
        shadow.false_acceptances + shadow.false_rejections,
        0,
        "{:?}",
        shadow.mismatches
    );
}

#[test]
fn local_reference_region_merge_is_conservative_across_branch_and_loop() {
    use vie_syntax::{Expr, ReferenceKind, RegionId, Stmt, Type, UnaryOp};
    for source in [
        "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; jika benar { vakh r } jika tidak {} vout(r) }",
        "fungsi utama() hasil void { ubah x = 1; buat r = vpin x; selama salah { vakh r } vout(r) }",
    ] {
        let mut program = parse(source).unwrap();
        let function = &mut program.functions[0];
        let Stmt::Let { ty, .. } = &mut function.body[1] else {
            panic!("reference let");
        };
        *ty = Some(Type::Reference {
            kind: ReferenceKind::Shared,
            referent: Box::new(Type::I32),
            region: RegionId(5),
        });
        let print_index = function
            .body
            .iter()
            .position(|stmt| matches!(stmt, Stmt::Print(..)))
            .unwrap();
        let Stmt::Print(value, span) = &mut function.body[print_index] else {
            unreachable!()
        };
        *value = Expr::Unary {
            op: UnaryOp::Deref,
            value: Box::new(Expr::Name("r".into(), *span)),
            span: *span,
        };
        let report = perify_shadow(&program).expect("AST/HIR should both produce a CFG decision");
        assert_eq!(
            report.false_acceptances + report.false_rejections,
            0,
            "{:?}",
            report.mismatches
        );
        assert_eq!(
            report.ast_accepted, 0,
            "loan may have ended on one CFG path: {source}"
        );
        assert_eq!(
            report.hir_accepted, 0,
            "strict HIR CFG must reject path-dependent inactive region: {source}"
        );
        let error =
            compile(&program).expect_err("use after branch/loop loan ending must be rejected");
        assert!(
            error.kode.starts_with("VUE-LOAN-") || error.kode.starts_with("VUE-PERIFY-"),
            "{}",
            error.kode
        );
    }
}

fn reference_parameter_program(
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
        let (borrow, declaration) = if kind == vie_syntax::ReferenceKind::Exclusive {
            ("vpinm", "ubah")
        } else {
            ("vpin", "buat")
        };
        format!(
            "fungsi kerja(r: i32) hasil void {{ vout(r) }} fungsi utama() hasil void {{ ubah x = 41; {declaration} r = {borrow} x; kerja(r); vakh r }}"
        )
    };
    let mut program = parse(&source).unwrap();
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
        let Stmt::Let { ty, .. } = &mut program.functions[1].body[1] else {
            panic!("caller reference binding")
        };
        *ty = Some(Type::Reference {
            kind,
            referent: Box::new(Type::I32),
            region: RegionId(777),
        });
    } else {
        let Stmt::Print(value, span) = &mut program.functions[0].body[0] else {
            panic!("callee read")
        };
        *value = Expr::Unary {
            op: UnaryOp::Deref,
            value: Box::new(Expr::Name("r".into(), *span)),
            span: *span,
        };
        let Stmt::Let { ty, .. } = &mut program.functions[1].body[1] else {
            panic!("caller reference binding")
        };
        *ty = Some(Type::Reference {
            kind,
            referent: Box::new(Type::I32),
            region: RegionId(777),
        });
    }
    program
}

#[test]
fn ast_and_hir_reference_parameter_native_aliases_caller_owner() {
    let program = reference_parameter_program(vie_syntax::ReferenceKind::Exclusive, true);
    let module = compile(&program).expect("exclusive parameter reference typechecks");
    let parity = perify_shadow(&program).expect("AST/HIR Perify decisions");
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    let mut outputs = Vec::new();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-param-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("build native caller and callee");
        let run = Command::new(&output)
            .output()
            .expect("run native executable");
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        outputs.push(run.stdout);
    }
    assert_eq!(outputs, [b"41\n42\n".to_vec(), b"41\n42\n".to_vec()]);
}

#[test]
fn shared_reference_parameter_reads_and_rejects_mutation() {
    let read = reference_parameter_program(vie_syntax::ReferenceKind::Shared, false);
    let module = compile(&read).expect("shared parameter read is valid");
    let parity = perify_shadow(&read).expect("AST/HIR parity");
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    let output = std::env::temp_dir().join(format!("vie-ref-param-read-{}", std::process::id()));
    build_native(&module, &output).unwrap();
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"41\n");

    let write = reference_parameter_program(vie_syntax::ReferenceKind::Shared, true);
    assert_eq!(compile(&write).unwrap_err().kode, "VUE-REF-011");
}

#[test]
fn function_reference_parameter_checks_kind_and_referent() {
    use vie_syntax::{ReferenceKind, RegionId, Type};
    let mut program = reference_parameter_program(ReferenceKind::Exclusive, false);
    program.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    assert_eq!(compile(&program).unwrap_err().kode, "VUE-TYPE-011");

    let mut program = reference_parameter_program(ReferenceKind::Exclusive, false);
    program.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I64),
        region: RegionId(0x8000_0000),
    };
    assert_eq!(compile(&program).unwrap_err().kode, "VUE-TYPE-011");
}

#[test]
fn same_exclusive_loan_cannot_be_passed_to_conflicting_parameters() {
    use vie_syntax::{Expr, ReferenceKind, RegionId, Stmt, Type};
    let mut program = parse("fungsi kerja(a: i32, b: i32) hasil void {} fungsi utama() hasil void { ubah x = 1; ubah r = vpinm x; kerja(r, r) }").unwrap();
    for param in &mut program.functions[0].params {
        param.ty = Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(0x8000_0000 + u32::from(param.name == "b")),
        };
    }
    let Stmt::Let { ty, .. } = &mut program.functions[1].body[1] else {
        panic!("reference local")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(888),
    });
    assert_eq!(compile(&program).unwrap_err().kode, "VUE-REF-016");

    // A direct borrow temporary is not a first-class pointer argument yet.
    let Stmt::Expr(Expr::Call(_, args, _), span) = &mut program.functions[1].body[2] else {
        panic!("call")
    };
    args[0] = Expr::Borrow {
        mutable: true,
        value: Box::new(Expr::Name("x".into(), *span)),
        span: *span,
    };
    assert_eq!(compile(&program).unwrap_err().kode, "VUE-TYPE-011");
}

#[test]
fn reference_parameter_forwards_through_nested_function_calls() {
    use vie_syntax::{Expr, ReferenceKind, RegionId, Stmt, Type, UnaryOp};
    let mut program = parse("fungsi akhir(r: i32) hasil void { r = 52 } fungsi tengah(r: i32) hasil void { akhir(r) } fungsi utama() hasil void { ubah x = 51; ubah r = vpinm x; tengah(r); vakh r; vout(x) }").unwrap();
    for function in &mut program.functions[..2] {
        function.params[0].ty = Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(0x8000_0000),
        };
    }
    let Stmt::Let { ty, .. } = &mut program.functions[2].body[1] else {
        panic!("reference local")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(901),
    });
    let span = Default::default();
    let Stmt::Assign { name, .. } = &program.functions[0].body[0] else {
        panic!("assignment")
    };
    let name = name.clone();
    program.functions[0].body.insert(
        0,
        Stmt::Print(
            Expr::Unary {
                op: UnaryOp::Deref,
                value: Box::new(Expr::Name(name, span)),
                span,
            },
            span,
        ),
    );
    let module = compile(&program).expect("region is forwarded synchronously without escape");
    let parity = perify_shadow(&program).unwrap();
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-nested-call-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"51\n52\n");
    }
}

#[test]
fn sibling_field_references_can_cross_function_boundary_as_native_aliases() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let source = "struktur Pair { left: i32, right: i32 } fungsi setpair(a: i32, b: i32) hasil void { a = 12; b = 34 } fungsi utama() hasil void { ubah data: Pair = Pair { left: 1, right: 2 }; ubah a = vpinm data.left; ubah b = vpinm data.right; setpair(a, b); vakh a; vakh b; vout(data.left); vout(data.right) }";
    let mut program = parse(source).unwrap();
    program.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    program.functions[0].params[1].ty = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0001),
    };
    for (index, local_name) in ["a", "b"].iter().enumerate() {
        let Stmt::Let { name, ty, .. } = &mut program.functions[1].body[1 + index] else {
            panic!("borrow local")
        };
        assert_eq!(name, local_name);
        *ty = Some(Type::Reference {
            kind: ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(910 + index as u32),
        });
    }
    let module = compile(&program).expect("sibling exclusive projections are disjoint");
    let parity = perify_shadow(&program).unwrap();
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-sibling-call-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"12\n34\n");
    }
}

#[test]
fn owner_move_and_reference_escape_stay_rejected_across_calls() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let mut program = reference_parameter_program(ReferenceKind::Exclusive, true);
    let Stmt::Let { ty, .. } = &mut program.functions[1].body[1] else {
        panic!("borrow local")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(922),
    });
    program.functions[1].body.insert(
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
        compile(&program).is_err(),
        "owner cannot move before loan end"
    );
}

#[test]
fn reference_parameter_calls_preserve_loans_across_branch_loop_and_shadow_scope() {
    use vie_syntax::{Expr, ReferenceKind, RegionId, Stmt, Type};
    let source = "fungsi baca(r: i32) hasil void { vout(r) } fungsi utama() hasil void { ubah x = 7; buat r = vpin x; jika benar { baca(r) } jika tidak {} selama salah { baca(r) } jika benar { buat r = 9; vout(r) } vakh r; vout(x) }";
    let mut program = parse(source).unwrap();
    program.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    let Stmt::Print(value, span) = &mut program.functions[0].body[0] else {
        panic!("callee print")
    };
    *value = Expr::Unary {
        op: vie_syntax::UnaryOp::Deref,
        value: Box::new(Expr::Name("r".into(), *span)),
        span: *span,
    };
    let Stmt::Let { ty, .. } = &mut program.functions[1].body[1] else {
        panic!("outer ref")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(930),
    });
    let parity = perify_shadow(&program).unwrap();
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    let module = compile(&program).unwrap();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-cfg-call-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"7\n9\n7\n");
    }
}

#[test]
fn nested_struct_field_reference_parameter_keeps_native_gep_origin() {
    use vie_syntax::{ReferenceKind, RegionId, Stmt, Type};
    let source = "struktur Point { x: i32, y: i32 } struktur Boxed { point: Point, tail: i32 } fungsi set(v: i32) hasil void { v = 77 } fungsi utama() hasil void { ubah data: Boxed = Boxed { point: Point { x: 3, y: 17 }, tail: 99 }; ubah pin = vpinm data.point.y; set(pin); vakh pin; vout(data.point.x); vout(data.point.y); vout(data.tail) }";
    let mut program = parse(source).unwrap();
    program.functions[0].params[0].ty = Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    let Stmt::Let { ty, .. } = &mut program.functions[1].body[1] else {
        panic!("nested ref")
    };
    *ty = Some(Type::Reference {
        kind: ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(950),
    });
    let module = compile(&program).expect("nested field reference parameter is sound");
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-nested-field-param-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"3\n77\n99\n");
    }
}

fn reference_return_program(kind: vie_syntax::ReferenceKind, nested: bool) -> vie_syntax::Program {
    use vie_syntax::{Expr, RegionId, Stmt, Type};
    let source = if nested {
        "fungsi identitas(r: i32) hasil i32 { kembalikan r } fungsi utama() hasil void { ubah x = 41; ubah r = vpinm x; ubah a = identitas(r); ubah b = identitas(a); b = 42; vakh r; vout(x) }"
    } else if kind == vie_syntax::ReferenceKind::Exclusive {
        "fungsi identitas(r: i32) hasil i32 { kembalikan r } fungsi utama() hasil void { ubah x = 41; ubah r = vpinm x; ubah returned_ref = identitas(r); returned_ref = 42; vakh r; vout(x) }"
    } else {
        "fungsi identitas(r: i32) hasil i32 { kembalikan r } fungsi utama() hasil void { ubah x = 41; buat r = vpin x; buat returned_ref = identitas(r); vout(returned_ref); vakh r; vout(x) }"
    };
    let mut program = parse(source).unwrap();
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
        region: RegionId(777),
    };
    let main = &mut program.functions[1];
    let old_body = std::mem::take(&mut main.body);
    let owner_decl = old_body[0].clone();
    let owner_read = old_body.last().unwrap().clone();
    let mut scoped = old_body[1..old_body.len() - 1].to_vec();
    scoped.retain(|statement| !matches!(statement, Stmt::EndBorrow { .. }));
    let Stmt::Let { ty, .. } = &mut scoped[0] else {
        panic!("caller borrow")
    };
    *ty = Some(caller_reference);
    if kind == vie_syntax::ReferenceKind::Shared && !nested {
        let Stmt::Print(value, span) = &mut scoped[2] else {
            panic!("shared return read")
        };
        *value = Expr::Unary {
            op: vie_syntax::UnaryOp::Deref,
            value: Box::new(Expr::Name("returned_ref".into(), *span)),
            span: *span,
        };
    }
    main.body = vec![
        owner_decl,
        Stmt::If {
            cond: Expr::Bool(true, Default::default()),
            yes: scoped,
            no: Vec::new(),
            span: Default::default(),
        },
        owner_read,
    ];
    program
}

#[test]
fn ast_hir_reference_return_aliases_owner_and_preserves_exclusive_loan() {
    let program = reference_return_program(vie_syntax::ReferenceKind::Exclusive, false);
    let module =
        compile(&program).expect("identity return preserves exclusive parameter provenance");
    let parity = perify_shadow(&program).expect("AST and HIR loan decisions match");
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    let mut outputs = Vec::new();
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-return-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native reference-return build");
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        outputs.push(run.stdout);
    }
    assert_eq!(outputs, [b"42\n".to_vec(), b"42\n".to_vec()]);
}

#[test]
fn ast_hir_shared_reference_return_reads_original_owner_and_nested_return_keeps_loan() {
    let program = reference_return_program(vie_syntax::ReferenceKind::Shared, false);
    let module = compile(&program).expect("shared reference return");
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-return-shared-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"41\n41\n");
    }
    let nested = reference_return_program(vie_syntax::ReferenceKind::Exclusive, true);
    let module = compile(&nested).expect("nested identity return retains origin");
    let shadow = perify_shadow(&nested).unwrap();
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    let output = std::env::temp_dir().join(format!("vie-ref-return-nested-{}", std::process::id()));
    build_native(&module, &output).unwrap();
    let run = Command::new(&output).output().unwrap();
    let _ = std::fs::remove_file(output);
    assert!(run.status.success());
    assert_eq!(run.stdout, b"42\n");
}

#[test]
fn reference_return_rejects_non_origin_and_signature_mismatches() {
    use vie_syntax::{Expr, RegionId, Stmt, Type};
    let mut local = reference_return_program(vie_syntax::ReferenceKind::Shared, false);
    local.functions[0].body[0] =
        Stmt::Return(Some(Expr::Int(1, Default::default())), Default::default());
    assert!(compile(&local).is_err(), "wrong return value type");
    let mut mismatch = reference_return_program(vie_syntax::ReferenceKind::Shared, false);
    mismatch.functions[0].result = Type::Reference {
        kind: vie_syntax::ReferenceKind::Exclusive,
        referent: Box::new(Type::I64),
        region: RegionId(0x8000_0000),
    };
    assert!(compile(&mismatch).is_err(), "kind and referent must match");
    let mut wrong_param = reference_return_program(vie_syntax::ReferenceKind::Shared, false);
    if let Stmt::If { yes, .. } = &mut wrong_param.functions[1].body[1] {
        yes[0] = Stmt::Return(
            Some(Expr::Name("x".into(), Default::default())),
            Default::default(),
        );
    }
    assert!(
        compile(&wrong_param).is_err(),
        "owner value is not a reference origin"
    );
}

#[test]
fn returned_reference_keeps_owner_locked_and_scope_exit_releases_loan() {
    use vie_syntax::{Expr, Stmt};
    let mut exclusive = reference_return_program(vie_syntax::ReferenceKind::Exclusive, false);
    let Stmt::If { yes, .. } = &mut exclusive.functions[1].body[1] else {
        panic!("returned loan scope")
    };
    yes.insert(
        3,
        Stmt::EndBorrow {
            name: "r".into(),
            span: Default::default(),
        },
    );
    yes.insert(
        4,
        Stmt::Print(
            Expr::Name("x".into(), Default::default()),
            Default::default(),
        ),
    );
    assert!(
        compile(&exclusive).is_err(),
        "owner reads conflict with returned exclusive alias"
    );
    let mut moving = reference_return_program(vie_syntax::ReferenceKind::Exclusive, false);
    let Stmt::If { yes, .. } = &mut moving.functions[1].body[1] else {
        panic!("returned loan scope")
    };
    yes.insert(
        3,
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
    assert!(
        compile(&moving).is_err(),
        "owner move conflicts with returned alias"
    );
    let mut shared = reference_return_program(vie_syntax::ReferenceKind::Shared, false);
    let Stmt::If { yes, .. } = &mut shared.functions[1].body[1] else {
        panic!("returned loan scope")
    };
    yes.insert(
        3,
        Stmt::Assign {
            name: "x".into(),
            value: Expr::Int(9, Default::default()),
            span: Default::default(),
        },
    );
    assert!(
        compile(&shared).is_err(),
        "owner writes conflict with returned shared alias"
    );
    let released = reference_return_program(vie_syntax::ReferenceKind::Exclusive, false);
    assert!(
        compile(&released).is_ok(),
        "scope exit of both aliases releases origin loan before owner read"
    );
}

#[test]
fn reference_return_origin_can_select_second_reference_parameter() {
    use vie_syntax::{RegionId, Stmt, Type};
    let source = "fungsi pilih(a: i32, b: i32) hasil i32 { kembalikan b } fungsi utama() hasil void { ubah x = 11; ubah y = 22; jika benar { ubah rx = vpinm x; ubah ry = vpinm y; ubah returned_ref = pilih(rx, ry); returned_ref = 55 } vout(x); vout(y) }";
    let mut program = parse(source).unwrap();
    let first = Type::Reference {
        kind: vie_syntax::ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    let second = Type::Reference {
        kind: vie_syntax::ReferenceKind::Exclusive,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0001),
    };
    program.functions[0].params[0].ty = first.clone();
    program.functions[0].params[1].ty = second.clone();
    program.functions[0].result = second;
    let Stmt::If { yes, .. } = &mut program.functions[1].body[2] else {
        panic!("two-loan scope")
    };
    for (index, region) in [(0usize, 801u32), (1usize, 802u32)] {
        let Stmt::Let { ty, .. } = &mut yes[index] else {
            panic!("reference argument")
        };
        *ty = Some(Type::Reference {
            kind: vie_syntax::ReferenceKind::Exclusive,
            referent: Box::new(Type::I32),
            region: RegionId(region),
        });
    }
    let module = compile(&program).expect("result is tied to second formal parameter");
    let parity = perify_shadow(&program).unwrap();
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-ref-return-second-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).unwrap();
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"11\n55\n");
    }
}

#[test]
fn reference_return_rejects_local_borrow_and_path_dependent_origins() {
    use vie_syntax::{RegionId, Stmt, Type};
    let mut local = parse("fungsi bad(r: i32) hasil i32 { ubah owner = 7; buat local_ref = vpin owner; kembalikan local_ref } fungsi utama() hasil void {}").unwrap();
    let reference = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    local.functions[0].params[0].ty = reference.clone();
    local.functions[0].result = reference.clone();
    let Stmt::Let { ty, .. } = &mut local.functions[0].body[1] else {
        panic!("local borrow")
    };
    *ty = Some(Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(10),
    });
    assert!(
        compile(&local).is_err(),
        "local owner borrow cannot escape the function"
    );

    let mut branch = parse("fungsi choose(flag: bool, a: i32, b: i32) hasil i32 { jika flag { kembalikan a } jika tidak { kembalikan b } } fungsi utama() hasil void {}").unwrap();
    let a = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0000),
    };
    let b = Type::Reference {
        kind: vie_syntax::ReferenceKind::Shared,
        referent: Box::new(Type::I32),
        region: RegionId(0x8000_0001),
    };
    branch.functions[0].params[1].ty = a.clone();
    branch.functions[0].params[2].ty = b;
    branch.functions[0].result = a;
    assert!(
        compile(&branch).is_err(),
        "different return origins across branches are rejected"
    );
}

#[test]
fn public_reference_source_file_builds_and_runs_in_ast_and_hir_backends() {
    let source = include_str!("../../../contoh/rujukan.un");
    let program = parse(source).expect("reference example is ordinary .un source");
    let module = compile(&program).expect("public reference syntax reaches type checking");
    let shadow = perify_shadow(&program).expect("AST and HIR preserve public syntax loans");
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-public-reference-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native build from public .un reference source");
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"41\n43\n");
    }
}

#[test]
fn public_reference_syntax_rejects_shared_write_and_argument_kind_mismatch() {
    let shared_write = parse(
        "fungsi tulis_bersama(nilai: rujukan<i32>) hasil void { nilai = 9 } fungsi utama() hasil void {}",
    )
    .unwrap();
    assert!(
        compile(&shared_write).is_err(),
        "shared reference cannot be written through"
    );

    let mismatch = parse("fungsi ubah_nilai(nilai: rujukan_eksklusif<i32>) hasil void { nilai = 9 } fungsi utama() hasil void { ubah pemilik = 1; buat bersama: rujukan<i32> = vpin pemilik; ubah_nilai(bersama) }").unwrap();
    assert!(
        compile(&mismatch).is_err(),
        "shared argument cannot satisfy an exclusive parameter"
    );

    let bad_origin = parse(
        "fungsi gagal(nilai: rujukan_eksklusif<i32>) hasil rujukan_eksklusif_dari<tidak_ada, i32> { kembalikan nilai }",
    );
    assert!(
        bad_origin.is_err(),
        "unknown return origin gets a located parser diagnostic"
    );
}

#[test]
fn public_struct_reference_fields_alias_and_move_in_ast_and_hir_native() {
    let source = include_str!("../../../contoh/rujukan_struct.un");
    let program = parse(source).expect("Struct reference example parses from source");
    let module = compile(&program).expect("Struct reference fields pass AST and HIR checks");
    let shadow = perify_shadow(&program).expect("AST and HIR Perify preserve field loans");
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-struct-reference-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native struct reference build");
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"41\n41\n42\n");
    }
}

#[test]
fn struct_reference_field_rejects_conflicts_bad_origin_and_escape() {
    let owner_write = parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x }; x = 2 }").unwrap();
    assert!(
        compile(&owner_write).is_err(),
        "owner write conflicts with shared reference stored in Struct"
    );
    let owner_move = parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x }; buat y = vlih x }").unwrap();
    assert!(
        compile(&owner_move).is_err(),
        "owner move conflicts with stored reference"
    );
    let wrong_type = parse("struktur S { r: rujukan<i64>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x } }").unwrap();
    assert!(
        compile(&wrong_type).is_err(),
        "referent type mismatch is rejected"
    );
    let wrong_kind = parse("struktur S { r: rujukan_eksklusif<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { r: vpin x } }").unwrap();
    assert!(
        compile(&wrong_kind).is_err(),
        "shared/exclusive mismatch is rejected"
    );
    let bad_origin = parse(
        "struktur S { r: rujukan<i32>, } fungsi utama() hasil void { buat s: S = S { r: vpin 1 } }",
    )
    .unwrap();
    assert!(
        compile(&bad_origin).is_err(),
        "temporary expression cannot become an owner origin"
    );
    let escape = parse("struktur S { r: rujukan<i32>, } fungsi buat_s() hasil S { ubah x = 1; kembalikan S { r: vpin x } } fungsi utama() hasil void {}").unwrap();
    assert!(
        compile(&escape).is_err(),
        "Struct with reference cannot escape its owner scope"
    );
    let shared_write = parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; ubah s: S = S { r: vpin x }; s.r = 4 }").unwrap();
    assert!(
        compile(&shared_write).is_err(),
        "shared reference field cannot write its owner"
    );
    let exclusive_owner_read = parse("struktur S { r: rujukan_eksklusif<i32>, } fungsi utama() hasil void { ubah x = 1; ubah s: S = S { r: vpinm x }; vout(x) }").unwrap();
    assert!(
        compile(&exclusive_owner_read).is_err(),
        "owner read conflicts with active exclusive field loan"
    );
    let conflicting_multi = parse("struktur S { a: rujukan_eksklusif<i32>, b: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { a: vpinm x, b: vpin x } }").unwrap();
    assert!(
        compile(&conflicting_multi).is_err(),
        "conflicting exclusive and shared borrows in same Struct are rejected"
    );
    let nested_escape = parse("struktur Inner { r: rujukan<i32>, } struktur Outer { inner: Inner, } fungsi buat_o() hasil Outer { ubah x = 1; kembalikan Outer { inner: Inner { r: vpin x } } } fungsi utama() hasil void {}").unwrap();
    assert!(
        compile(&nested_escape).is_err(),
        "nested stored reference cannot escape its local owner"
    );
}

#[test]
fn struct_reference_field_rejects_reassignment_and_untracked_construction() {
    let reassign_construct = parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; ubah y = 2; ubah s: S = S { r: vpin x }; s = S { r: vpin y }; y = 3 }").unwrap();
    assert_eq!(
        compile(&reassign_construct).unwrap_err().kode,
        "VUE-LOAN-015"
    );

    let reassign_move = parse("struktur S { r: rujukan_eksklusif<i32>, } fungsi utama() hasil void { ubah x = 1; ubah y = 2; ubah s1: S = S { r: vpinm x }; ubah s2: S = S { r: vpinm y }; s1 = vlih s2; y = 3 }").unwrap();
    assert_eq!(compile(&reassign_move).unwrap_err().kode, "VUE-LOAN-015");

    let temp_construct_deref = parse("struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; vout(*S { r: vpin x }.r) }").unwrap();
    assert_eq!(
        compile(&temp_construct_deref).unwrap_err().kode,
        "VUE-LOAN-002"
    );

    let unused_construct = parse(
        "struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; S { r: vpin x } }",
    )
    .unwrap();
    assert_eq!(compile(&unused_construct).unwrap_err().kode, "VUE-LOAN-002");
}

#[test]
fn phase3e_multi_field_and_nested_struct_references_build_and_run_natively() {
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

fungsi baca_pasangan(p: Pasangan) hasil i32 {
    kembalikan *p.baca + *p.tulis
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
        vout(baca_pasangan(p))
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
    let program = parse(source).expect("Phase 3E multi-field and nested struct source parses");
    let module = compile(&program).expect("Phase 3E program compiles");
    let shadow = perify_shadow(&program).expect("AST and HIR Perify shadow check");
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-phase3e-multi-nested-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native build");
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"35\n25\n57\n15\n35\n");
    }
}

#[test]
fn phase3e_reassignment_branch_loop_and_param_wrapping_natively() {
    let source = r#"
struktur Kotak {
    r: rujukan<i32>,
}

fungsi bungkus(p: rujukan<i32>) hasil Kotak {
    buat k: Kotak = Kotak { r: p }
    kembalikan k
}

fungsi utama() hasil void {
    ubah x = 10
    ubah y = 20
    ubah z = 30
    ubah k: Kotak = Kotak { r: vpin x }
    k = Kotak { r: vpin y }
    x = 11
    vout(*k.r)

    jika benar {
        k = Kotak { r: vpin z }
    } jika tidak {}
    vout(*k.r)

    ubah i = 0
    selama i < 2 {
        buat rx: rujukan<i32> = vpin x
        buat w: Kotak = bungkus(rx)
        vout(*w.r)
        i = i + 1
    }
}
"#;
    let program = parse(source).expect("Phase 3E reassignment/branch/loop parses");
    let module = compile(&program).expect("Phase 3E reassignment/branch/loop compiles");
    let shadow = perify_shadow(&program).expect("AST and HIR Perify shadow check");
    assert!(shadow.mismatches.is_empty(), "{:?}", shadow.mismatches);
    for build in [build_native_ast, build_native] {
        let output = std::env::temp_dir().join(format!(
            "vie-phase3e-reassign-{}-{}",
            std::process::id(),
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native build");
        let run = Command::new(&output).output().unwrap();
        let _ = std::fs::remove_file(output);
        assert!(run.status.success());
        assert_eq!(run.stdout, b"20\n30\n11\n11\n");
    }
}

#[test]
fn phase3e_rejects_dangling_branch_reassignment_and_mixed_return_origins() {
    let dangling_branch = parse(
        "struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; ubah s: S = S { r: vpin x }; jika benar { ubah y = 2; s = S { r: vpin y } } jika tidak {} }",
    )
    .unwrap();
    assert_eq!(compile(&dangling_branch).unwrap_err().kode, "VUE-REF-025");

    let mixed_return = parse(
        "struktur S { r: rujukan<i32>, } fungsi f(p: S, c: bool) hasil S { ubah x = 1; ubah s: S = S { r: vpin x }; jika c { s = p } jika tidak {} kembalikan s } fungsi utama() hasil void {}",
    )
    .unwrap();
    assert_eq!(compile(&mixed_return).unwrap_err().kode, "VUE-REF-025");

    let same_exclusive_twice = parse(
        "struktur S { a: rujukan_eksklusif<i32>, b: rujukan_eksklusif<i32>, } fungsi utama() hasil void { ubah x = 1; buat s: S = S { a: vpinm x, b: vpinm x } }",
    )
    .unwrap();
    assert!(compile(&same_exclusive_twice).is_err());

    let branch_old_owner_locked = parse(
        "struktur S { r: rujukan<i32>, } fungsi utama() hasil void { ubah x = 1; ubah y = 2; ubah s: S = S { r: vpin x }; jika benar { s = S { r: vpin y } } jika tidak {} x = 3 }",
    )
    .unwrap();
    assert_eq!(
        compile(&branch_old_owner_locked).unwrap_err().kode,
        "VUE-LOAN-015"
    );
}

#[test]
fn self_hosting_builtins_lists_struct_text_and_file_io_run_natively() {
    let tmp_dir = std::env::temp_dir().join(format!(
        "vie-selfhost-builtins-{}-{}",
        std::process::id(),
        NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let out_file = tmp_dir.join("uji.txt");
    let out_file_str = out_file.to_string_lossy().replace('\\', "\\\\");

    let source = format!(
        r#"
struktur Token {{
    jenis: i32,
    isi: teks,
}}

fungsi cetak_token(t: Token) hasil void {{
    vout(t.jenis)
    vout(t.isi)
}}

fungsi utama() hasil void {{
    ubah tok: Token = Token {{ jenis: 7, isi: "halo" }}
    tok.isi = "unicorn"
    cetak_token(tok)

    pastikan(teks_panjang("abc") == 3)
    pastikan(teks_byte("ABC", 1) == 66)
    pastikan(teks_sama("abc", "abc"))
    pastikan(!teks_sama("abc", "abd"))
    pastikan(teks_sama(teks_gabung("uni", "corn"), "unicorn"))
    pastikan(teks_sama(teks_potong("unicorn", 3, 4), "corn"))
    pastikan(teks_sama(i32_ke_teks(42), "42"))
    pastikan(teks_ke_i32("123") == 123)
    pastikan(teks_sama(byte_ke_teks(65), "A"))

    buat di = daftar_i32_buat()
    ubah k = 0
    selama k < 25 {{
        daftar_i32_tambah(di, k * 2)
        k = k + 1
    }}
    pastikan(daftar_i32_panjang(di) == 25)
    pastikan(daftar_i32_ambil(di, 20) == 40)
    daftar_i32_ubah(di, 20, 99)
    pastikan(daftar_i32_ambil(di, 20) == 99)

    buat dt = daftar_teks_buat()
    ubah m = 0
    selama m < 20 {{
        daftar_teks_tambah(dt, "x")
        m = m + 1
    }}
    daftar_teks_ubah(dt, 0, "A")
    daftar_teks_ubah(dt, 19, "Z")
    pastikan(daftar_teks_panjang(dt) == 20)
    buat gabungan = daftar_teks_gabung(dt)
    pastikan(teks_panjang(gabungan) == 20)
    pastikan(teks_sama(teks_potong(gabungan, 0, 1), "A"))
    pastikan(teks_sama(teks_potong(gabungan, 19, 1), "Z"))

    buat ok_tulis = vfout("{out_file_str}", "baris1")
    pastikan(ok_tulis)
    buat isi_file = vfin("{out_file_str}")
    pastikan(teks_sama(isi_file, "baris1"))
    pastikan(varg_jumlah() >= 2)
    vout(varg(1))
    pastikan(vexec("true") == 0)
}}
"#
    );

    let program = parse(&source).unwrap();
    let module = compile(&program).expect("self-hosting builtins compile");
    let parity = perify_shadow(&program).unwrap();
    assert!(parity.mismatches.is_empty(), "{:?}", parity.mismatches);

    for build in [build_native_ast, build_native] {
        let output = tmp_dir.join(format!(
            "bin-{}",
            NOMOR_ARTEFAK.fetch_add(1, Ordering::Relaxed)
        ));
        build(&module, &output).expect("native build");
        let run = Command::new(&output).arg("arg_uji").output().unwrap();
        let _ = std::fs::remove_file(&output);
        assert!(
            run.status.success(),
            "stderr: {:?}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert_eq!(run.stdout, b"7\nunicorn\narg_uji\n");
    }
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
