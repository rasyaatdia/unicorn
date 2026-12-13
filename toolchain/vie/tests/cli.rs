use std::process::Command;

fn vie() -> Command {
    Command::new(env!("CARGO_BIN_EXE_vie"))
}

#[test]
fn target_reports_detected_clang_host_without_claiming_cross_support() {
    let output = vie().arg("target").output().expect("run vie target");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Clang target:"));
    assert!(stdout.contains("cross-target belum dijanjikan"));
}

#[test]
fn init_creates_a_real_project_scaffold() {
    let parent = std::env::temp_dir().join(format!(
        "vie-init-cli-parent-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&parent).unwrap();
    let name = "sample_project";
    let root = parent.join(name);
    let output = vie()
        .current_dir(&parent)
        .args(["init", name])
        .output()
        .expect("run vie init");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(root.join("project.vie").is_file());
    assert!(root.join("src/main.un").is_file());
    std::fs::remove_dir_all(parent).unwrap();
}

#[test]
fn cyclic_local_import_graph_is_visited_once_and_checked_as_one_program() {
    let root = std::env::temp_dir().join(format!(
        "vie-cycle-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("project.vie"),
        "[project]\nname = \"cycle\"\n[build]\ntarget = \"host\"\nmode = \"debug\"\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/main.un"),
        "masukan <a>\nfungsi utama() hasil void { vout(nilai()) }",
    )
    .unwrap();
    std::fs::write(
        root.join("src/a.un"),
        "masukan <main>\nfungsi nilai() hasil i32 { kembalikan 42 }",
    )
    .unwrap();
    let output = vie()
        .args(["check", root.to_str().unwrap()])
        .output()
        .expect("run vie check");
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn repeated_native_builds_are_byte_identical_on_the_same_host() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let source = workspace.join("contoh/halo.un");
    let scratch = workspace.join("target").join(format!(
        "vie-repro-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&scratch).unwrap();
    let first = scratch.join("first");
    let second = scratch.join("second");
    for output in [&first, &second] {
        let result = vie()
            .args([
                "build",
                source.to_str().unwrap(),
                "-o",
                output.to_str().unwrap(),
            ])
            .output()
            .expect("run vie build");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let a = std::fs::read(&first).unwrap();
    let b = std::fs::read(&second).unwrap();
    std::fs::remove_dir_all(scratch).unwrap();
    assert_eq!(a, b, "same source/toolchain should produce identical bytes");
}

#[test]
fn doc_generates_signatures_from_a_validated_module_graph() {
    let root = std::env::temp_dir().join(format!(
        "vie-doc-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("main.un");
    let code = r#"modul contoh
struktur Titik { x: i32, y: i64, }
fungsi salin(t: Titik) hasil Titik { kembalikan t }
fungsi jumlah(a: i32, b: i64) hasil i64 { kembalikan b }
fungsi utama() hasil void {}
"#;
    std::fs::write(&source, code).unwrap();
    let output = vie().arg("doc").arg(&source).output().expect("run vie doc");
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let markdown = String::from_utf8(output.stdout).unwrap();
    assert!(markdown.contains("Modul: `contoh`"));
    assert!(markdown.contains("### `Titik`"));
    assert!(markdown.contains("- `x`: `i32`"));
    assert!(markdown.contains("- `y`: `i64`"));
    assert!(markdown.contains("`fungsi salin(t: Titik) hasil Titik`"));
    assert!(markdown.contains("`fungsi jumlah(a: i32, b: i64) hasil i64`"));
}

#[test]
fn doc_rejects_programs_that_fail_semantic_validation() {
    let root = std::env::temp_dir().join(format!(
        "vie-doc-invalid-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("main.un");
    std::fs::write(&source, "fungsi utama() hasil void { vout(tidak_ada) }\n").unwrap();
    let output = vie().arg("doc").arg(&source).output().expect("run vie doc");
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(!output.stderr.is_empty());
    assert!(output.stdout.is_empty());
}

#[test]
fn test_discovers_compiles_and_executes_un_programs_in_a_project() {
    let root = std::env::temp_dir().join(format!(
        "vie-test-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("tests/nested")).unwrap();
    std::fs::write(
        root.join("project.vie"),
        "[project]\nname = \"test_cli\"\n[build]\ntarget = \"host\"\nmode = \"debug\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/main.un"), "fungsi utama() hasil void {}\n").unwrap();
    std::fs::write(
        root.join("tests/a.un"),
        "fungsi utama() hasil void { pastikan(1 == 1); vout(\"test a\") }\n",
    )
    .unwrap();
    std::fs::write(
        root.join("tests/nested/b.un"),
        "fungsi utama() hasil void { pastikan(2 + 2 == 4); vout(\"test b\") }\n",
    )
    .unwrap();
    let output = vie()
        .args(["test", root.to_str().unwrap()])
        .output()
        .expect("run vie test");
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("2 program test lulus"));
    assert!(stdout.contains("tests/a.un"));
    assert!(stdout.contains("tests/nested/b.un"));
}

#[test]
fn test_rejects_empty_test_directory_instead_of_reporting_success() {
    let root = std::env::temp_dir().join(format!(
        "vie-empty-test-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::write(
        root.join("project.vie"),
        "[project]\nname = \"empty_test\"\n[build]\ntarget = \"host\"\nmode = \"debug\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/main.un"), "fungsi utama() hasil void {}\n").unwrap();
    let output = vie()
        .args(["test", root.to_str().unwrap()])
        .output()
        .expect("run vie test");
    let _ = std::fs::remove_dir_all(&root);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("tidak ada file test"));
}

#[test]
fn lint_checks_canonical_format_and_semantic_validity() {
    let root = std::env::temp_dir().join(format!(
        "vie-lint-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let source = root.join("main.un");
    std::fs::write(&source, "fungsi utama() hasil void {\n}\n").unwrap();
    let valid = vie()
        .arg("lint")
        .arg(&source)
        .output()
        .expect("run vie lint");
    assert!(
        valid.status.success(),
        "{}",
        String::from_utf8_lossy(&valid.stderr)
    );

    std::fs::write(&source, "fungsi utama() hasil void {}\n").unwrap();
    let style = vie()
        .arg("lint")
        .arg(&source)
        .output()
        .expect("run vie lint");
    assert!(!style.status.success());
    assert!(String::from_utf8_lossy(&style.stderr).contains("format kanonik"));

    std::fs::write(
        &source,
        "fungsi utama() hasil void {\n    vout(tidak_ada)\n}\n",
    )
    .unwrap();
    let semantic = vie()
        .arg("lint")
        .arg(&source)
        .output()
        .expect("run vie lint");
    let _ = std::fs::remove_dir_all(root);
    assert!(!semantic.status.success());
    let diagnostic = String::from_utf8_lossy(&semantic.stderr);
    assert!(diagnostic.contains("VUE-SEM-008") || diagnostic.contains("VUE-HIR-001"));
}

#[test]
fn test_fails_when_un_program_assertion_traps() {
    let root = std::env::temp_dir().join(format!(
        "vie-assert-test-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("tests")).unwrap();
    std::fs::write(
        root.join("project.vie"),
        "[project]\nname = \"assert_test\"\n[build]\ntarget = \"host\"\nmode = \"debug\"\n",
    )
    .unwrap();
    std::fs::write(root.join("src/main.un"), "fungsi utama() hasil void {}\n").unwrap();
    std::fs::write(
        root.join("tests/fails.un"),
        "fungsi utama() hasil void { pastikan(1 == 2) }\n",
    )
    .unwrap();
    let output = vie()
        .args(["test", root.to_str().unwrap()])
        .output()
        .expect("run vie test with failing assertion");
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        !output.status.success(),
        "assertion failure must fail the suite"
    );
}

#[test]
fn fmt_writes_all_project_sources_only_after_every_file_parses() {
    let root = std::env::temp_dir().join(format!(
        "vie-fmt-project-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(root.join("src/nested")).unwrap();
    std::fs::write(
        root.join("project.vie"),
        "[project]\nname = \"fmt_project\"\n[build]\ntarget = \"host\"\nmode = \"debug\"\n",
    )
    .unwrap();
    let main_path = root.join("src/main.un");
    let nested_path = root.join("src/nested/helper.un");
    let original_main = "fungsi utama() hasil void { vout(1) }\n";
    let original_nested = "fungsi helper() hasil i32 { kembalikan 2 }\n";
    std::fs::write(&main_path, original_main).unwrap();
    std::fs::write(&nested_path, original_nested).unwrap();
    let preview = vie()
        .args(["fmt", main_path.to_str().unwrap()])
        .output()
        .expect("run fmt preview");
    assert!(preview.status.success());
    assert_eq!(std::fs::read_to_string(&main_path).unwrap(), original_main);

    let formatted = vie()
        .args(["fmt", root.to_str().unwrap(), "--write"])
        .output()
        .expect("run project fmt");
    assert!(
        formatted.status.success(),
        "{}",
        String::from_utf8_lossy(&formatted.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&main_path).unwrap(),
        "fungsi utama() hasil void {\n    vout(1)\n}\n"
    );
    assert_eq!(
        std::fs::read_to_string(&nested_path).unwrap(),
        "fungsi helper() hasil i32 {\n    kembalikan 2\n}\n"
    );

    std::fs::write(&main_path, original_main).unwrap();
    std::fs::write(&nested_path, "fungsi (\n").unwrap();
    let malformed = vie()
        .args(["fmt", root.to_str().unwrap(), "--write"])
        .output()
        .expect("run fmt on malformed project");
    assert!(!malformed.status.success());
    assert_eq!(std::fs::read_to_string(&main_path).unwrap(), original_main);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn project_host_target_resolves_for_build_run_and_test() {
    for (case, target_config) in [("default", ""), ("explicit", "target = \"host\"\n")] {
        let root = std::env::temp_dir().join(format!(
            "vie-target-cli-{}-{}-{}",
            std::process::id(),
            case,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(root.join("tests")).unwrap();
        std::fs::create_dir_all(root.join("build")).unwrap();

        let name = format!("target_{case}");
        let manifest =
            format!("[project]\nname = \"{name}\"\n[build]\n{target_config}mode = \"debug\"\n");
        std::fs::write(root.join("project.vie"), manifest).unwrap();

        std::fs::write(
            root.join("src/main.un"),
            "fungsi utama() hasil void { vout(\"TARGET_RESOLVER_OK\") }\n",
        )
        .unwrap();

        std::fs::write(
            root.join("tests/basic.un"),
            "fungsi utama() hasil void { pastikan(1 == 1); vout(\"TEST_OK\") }\n",
        )
        .unwrap();

        let build = vie()
            .arg("build")
            .arg(&root)
            .output()
            .expect("run vie build project");

        assert!(
            build.status.success(),
            "build {case} gagal: {}",
            String::from_utf8_lossy(&build.stderr)
        );

        let executable = root.join("build").join(&name);
        assert!(
            executable.is_file(),
            "executable project {case} tidak ditemukan: {}",
            executable.display()
        );

        let run = vie()
            .arg("run")
            .arg(&root)
            .output()
            .expect("run vie run project");

        assert!(
            run.status.success(),
            "run {case} gagal: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        assert!(
            String::from_utf8_lossy(&run.stdout).contains("TARGET_RESOLVER_OK"),
            "output run {case} tidak sesuai"
        );

        let test = vie()
            .arg("test")
            .arg(&root)
            .output()
            .expect("run vie test project");

        assert!(
            test.status.success(),
            "test {case} gagal: {}",
            String::from_utf8_lossy(&test.stderr)
        );
        assert!(
            String::from_utf8_lossy(&test.stdout).contains("1 program test lulus"),
            "hasil test {case} tidak sesuai: {}",
            String::from_utf8_lossy(&test.stdout)
        );

        std::fs::remove_dir_all(&root).unwrap();
    }
}
