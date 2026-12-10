use std::path::{Path, PathBuf};
use std::process::Command;
use vie_build::{Project, load_sources};
use vie_compiler::{build_native_profile, compile};
use vie_syntax::{format_program, parse};

fn usage() -> ! {
    eprintln!(
        "Penggunaan:\n  vie new|init NAMA\n  vie check|periksa SUMBER.un|PROYEK\n  vie build|bangun SUMBER.un|PROYEK [-o KELUARAN]\n  vie run|jalankan SUMBER.un|PROYEK\n  vie test SUMBER.un|PROYEK\n  vie target\n  vie clean PROYEK\n  vie fmt SUMBER.un|PROYEK [--write]\n  vie lint SUMBER.un|PROYEK\n  vie doc SUMBER.un|PROYEK\n  vie doctor\n  vie version"
    );
    std::process::exit(2)
}
fn main() {
    if let Err(e) = run() {
        eprintln!("vie: {e}");
        std::process::exit(1)
    }
}
fn run() -> Result<(), String> {
    let mut a = std::env::args().skip(1);
    let command = a.next().unwrap_or_else(|| usage());
    if command == "version" || command == "versi" {
        println!("Unicorn bootstrap 0.1.0-dev (Rust, backend native LLVM)");
        return Ok(());
    }
    if command == "target" {
        if a.next().is_some() {
            return Err(
                "target saat ini melaporkan host saja; argumen tambahan tidak didukung".into(),
            );
        }
        let clang = clang();
        let output = Command::new(&clang)
            .arg("-dumpmachine")
            .output()
            .map_err(|e| format!("Clang tidak tersedia ({clang}): {e}"))?;
        if !output.status.success() {
            return Err("Clang gagal melaporkan target host".into());
        }
        let triple = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if triple.is_empty() {
            return Err("Clang mengembalikan target host kosong".into());
        }
        println!("Host: {}-{}", std::env::consts::ARCH, std::env::consts::OS);
        println!("Clang target: {triple}");
        println!("Status Unicorn: native host path tersedia; cross-target belum dijanjikan");
        return Ok(());
    }
    if command == "doctor" {
        println!(
            "Rust host: {}-{}",
            std::env::consts::ARCH,
            std::env::consts::OS
        );
        let clang = clang();
        let target = Command::new(&clang)
            .arg("-dumpmachine")
            .output()
            .map_err(|e| format!("Clang tidak tersedia ({clang}): {e}"))?;
        if !target.status.success() {
            return Err("Clang tidak dapat mengidentifikasi target host".into());
        }
        println!(
            "LLVM backend: {}",
            String::from_utf8_lossy(&target.stdout).trim()
        );
        return Ok(());
    }
    if command == "new" || command == "init" {
        let name = a.next().unwrap_or_else(|| usage());
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err("nama proyek hanya boleh berisi huruf ASCII, angka, '_' atau '-'".into());
        }
        let root = PathBuf::from(&name);
        if root.exists() {
            return Err(format!("direktori proyek sudah ada: {}", root.display()));
        }
        std::fs::create_dir_all(root.join("src")).map_err(|e| e.to_string())?;
        std::fs::write(
            root.join("project.vie"),
            format!(
                r#"[project]
name = "{name}"
version = "0.1.0"
edition = "2027"

[build]
target = "host"
mode = "debug"
"#
            ),
        )
        .map_err(|e| e.to_string())?;
        std::fs::write(
            root.join("src/main.un"),
            r#"fungsi utama() hasil void {
    vout("Halo Unicorn")
}
"#,
        )
        .map_err(|e| e.to_string())?;
        println!("Proyek dibuat: {}", root.display());
        return Ok(());
    }
    if command == "test" {
        let input = PathBuf::from(a.next().unwrap_or_else(|| usage()));
        if a.next().is_some() {
            return Err("test menerima satu file source atau proyek".into());
        }
        let (tests, root) = if input.is_dir() || input.extension().is_some_and(|e| e == "vie") {
            let project = Project::load(&input).map_err(|e| e.to_string())?;
            let test_root = project.root.join("tests");
            if !test_root.is_dir() {
                return Err(format!(
                    "direktori test tidak ditemukan: {}",
                    test_root.display()
                ));
            }
            (discover_tests(&test_root)?, project.root)
        } else {
            let root = input
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf();
            (vec![input.clone()], root)
        };
        if tests.is_empty() {
            return Err("tidak ada file test `.un` yang ditemukan".into());
        }
        for (index, source) in tests.iter().enumerate() {
            let ast =
                load_sources(source, &root).map_err(|e| format!("{}: {e}", source.display()))?;
            let ir = compile(&ast).map_err(|e| format!("{}: {e}", source.display()))?;
            let executable = unique_temp(&format!("test-{index}"));
            let result = (|| {
                build_native_profile(&ir, &executable, false)?;
                let output = Command::new(&executable)
                    .output()
                    .map_err(|e| format!("gagal menjalankan {}: {e}", source.display()))?;
                if !output.status.success() {
                    return Err(format!(
                        "{} gagal dengan status {}\n{}",
                        source.display(),
                        output.status,
                        String::from_utf8_lossy(&output.stderr)
                    ));
                }
                Ok(())
            })();
            let _ = std::fs::remove_file(&executable);
            result?;
            println!("lulus: {}", source.display());
        }
        println!("{} program test lulus", tests.len());
        return Ok(());
    }
    let input = PathBuf::from(a.next().unwrap_or_else(|| usage()));
    if command == "fmt" {
        let write = match a.next().as_deref() {
            None => false,
            Some("--write") | Some("-w") => true,
            Some(arg) => return Err(format!("argumen fmt tidak dikenal: {arg}")),
        };
        if a.next().is_some() {
            return Err("fmt menerima satu path dan opsi --write".into());
        }
        let sources = if input.is_dir() || input.extension().is_some_and(|e| e == "vie") {
            if !write {
                return Err(
                    "fmt proyek memerlukan --write; gunakan `vie fmt PROYEK --write`".into(),
                );
            }
            let project = Project::load(&input).map_err(|e| e.to_string())?;
            discover_tests(&project.root.join("src"))?
        } else {
            vec![input.clone()]
        };
        if sources.is_empty() {
            return Err("tidak ada source `.un` untuk diformat".into());
        }
        let mut formatted = Vec::with_capacity(sources.len());
        for source in sources {
            let text = std::fs::read_to_string(&source)
                .map_err(|e| format!("gagal membaca {}: {e}", source.display()))?;
            let ast = parse(&text).map_err(|e| format!("{}: {e}", source.display()))?;
            formatted.push((source, format_program(&ast)));
        }
        if write {
            for (source, text) in &formatted {
                atomic_write(source, text)?;
            }
            println!("{} source diformat", formatted.len());
        } else {
            print!("{}", formatted[0].1);
        }
        return Ok(());
    }
    if command == "lint" {
        if a.next().is_some() {
            return Err("lint menerima satu file source atau proyek".into());
        }
        let (entry, source_root, sources) =
            if input.is_dir() || input.extension().is_some_and(|e| e == "vie") {
                let project = Project::load(&input).map_err(|e| e.to_string())?;
                let root = project.root.join("src");
                let files = discover_tests(&root)?;
                (project.source, root, files)
            } else {
                let (entry, root) = source_and_root(&input)?;
                (entry.clone(), root, vec![entry])
            };
        if sources.is_empty() {
            return Err("tidak ada source `.un` di proyek".into());
        }
        for source in &sources {
            let text = std::fs::read_to_string(source)
                .map_err(|e| format!("gagal membaca {}: {e}", source.display()))?;
            let ast = parse(&text).map_err(|e| format!("{}: {e}", source.display()))?;
            if format_program(&ast) != text {
                return Err(format!(
                    "{} tidak mengikuti format kanonik; jalankan `vie fmt {}`",
                    source.display(),
                    source.display()
                ));
            }
        }
        let ast = load_sources(&entry, &source_root).map_err(|e| e.to_string())?;
        compile(&ast).map_err(|e| e.to_string())?;
        println!(
            "Lint lulus: format kanonik dan pemeriksaan semantic pada {} source",
            sources.len()
        );
        return Ok(());
    }
    if command == "doc" {
        if a.next().is_some() {
            return Err("doc saat ini menulis Markdown ke stdout dan menerima satu input".into());
        }
        let (source, source_root) = source_and_root(&input)?;
        let ast = load_sources(&source, &source_root).map_err(|e| e.to_string())?;
        compile(&ast).map_err(|e| e.to_string())?;
        print!("{}", render_docs(&ast));
        return Ok(());
    }
    if command == "clean" {
        let project = Project::load(&input).map_err(|e| e.to_string())?;
        let build = project.root.join(&project.output_directory);
        if build.exists() {
            std::fs::remove_dir_all(&build).map_err(|e| e.to_string())?;
        }
        println!("Artefak proyek dibersihkan: {}", build.display());
        return Ok(());
    }
    let mut explicit_output = None;
    while let Some(x) = a.next() {
        if x == "-o" || x == "--keluaran" {
            explicit_output = Some(PathBuf::from(a.next().unwrap_or_else(|| usage())))
        } else {
            return Err(format!("argumen tidak dikenal: {x}"));
        }
    }
    let (source, project_output, release, source_root) =
        if input.is_dir() || input.extension().is_some_and(|e| e == "vie") {
            let project = Project::load(&input).map_err(|e| e.to_string())?;
            let output = project.output();
            let source_root = project.root.join("src");
            (
                project.source,
                Some(output),
                project.mode == "release",
                source_root,
            )
        } else {
            let root = input
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf();
            (input.clone(), None, false, root)
        };
    let ast = load_sources(&source, &source_root).map_err(|e| e.to_string())?;
    let ir = compile(&ast).map_err(|e| e.to_string())?;
    match command.as_str() {
        "periksa" | "check" => println!(
            "Analisis sintaks, tipe, dan Perify subset lulus: {}",
            source.display()
        ),
        "bangun" | "build" => {
            let out = explicit_output
                .or(project_output)
                .unwrap_or_else(|| source.with_extension(""));
            build_native_profile(&ir, &out, release)?;
            println!("Executable native dibuat: {}", out.display())
        }
        "jalankan" | "run" => {
            let out = if let Some(path) = project_output {
                path
            } else {
                unique_temp("run")
            };
            build_native_profile(&ir, &out, release)?;
            let status = Command::new(&out)
                .status()
                .map_err(|e| format!("gagal menjalankan program: {e}"))?;
            if explicit_output.is_none() && input.extension().is_some_and(|e| e == "un") {
                let _ = std::fs::remove_file(&out);
            }
            if !status.success() {
                return Err(format!("program keluar dengan status {status}"));
            }
        }
        _ => usage(),
    }
    Ok(())
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let name = path
        .file_name()
        .ok_or_else(|| format!("path tanpa nama file: {}", path.display()))?;
    let temp = parent.join(format!(
        ".{}.vie-tmp-{}-{}",
        name.to_string_lossy(),
        std::process::id(),
        NEXT_FORMAT_TEMP.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::write(&temp, content).map_err(|e| format!("gagal menulis {}: {e}", temp.display()))?;
    if let Err(error) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("gagal mengganti {}: {error}", path.display()));
    }
    Ok(())
}
static NEXT_FORMAT_TEMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn discover_tests(root: &Path) -> Result<Vec<PathBuf>, String> {
    fn visit(dir: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
        let entries =
            std::fs::read_dir(dir).map_err(|e| format!("gagal membaca {}: {e}", dir.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                visit(&path, found)?;
            } else if kind.is_file() && path.extension().is_some_and(|e| e == "un") {
                found.push(path);
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    visit(root, &mut found)?;
    found.sort();
    Ok(found)
}

fn source_and_root(input: &Path) -> Result<(PathBuf, PathBuf), String> {
    if input.is_dir() || input.extension().is_some_and(|e| e == "vie") {
        let project = Project::load(input).map_err(|e| e.to_string())?;
        let root = project.root.join("src");
        Ok((project.source, root))
    } else {
        let root = input
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf();
        Ok((input.to_path_buf(), root))
    }
}

fn render_docs(program: &vie_syntax::Program) -> String {
    let mut out = String::from("# Dokumentasi API Unicorn\n\n");
    if let Some(module) = &program.modul {
        out.push_str(&format!("Modul: `{module}`\n\n"));
    }
    if !program.imports.is_empty() {
        out.push_str("## Impor\n\n");
        for import in &program.imports {
            out.push_str(&format!("- `{import}`\n"));
        }
        out.push('\n');
    }
    out.push_str("## Fungsi\n\n");
    for function in &program.functions {
        let params = function
            .params
            .iter()
            .map(|p| format!("{}: {}", p.name, type_name(&p.ty)))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!(
            "### `{}`\n\n`fungsi {}({}) hasil {}`\n\n",
            function.name,
            function.name,
            params,
            type_name(&function.result)
        ));
    }
    out
}

fn type_name(ty: &vie_syntax::Type) -> &'static str {
    match ty {
        vie_syntax::Type::Void => "void",
        vie_syntax::Type::I32 => "i32",
        vie_syntax::Type::I64 => "i64",
        vie_syntax::Type::F64 => "f64",
        vie_syntax::Type::Bool => "bool",
        vie_syntax::Type::Text => "teks",
        vie_syntax::Type::Char => "karakter",
    }
}

fn clang() -> String {
    std::env::var("CLANG").unwrap_or_else(|_| "clang".into())
}
fn unique_temp(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "vie-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
#[allow(dead_code)]
fn _is_project_path(path: &Path) -> bool {
    path.is_dir() || path.extension().is_some_and(|e| e == "vie")
}
