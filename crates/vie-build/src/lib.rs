//! VBM minimum: muat konfigurasi `.vie`, temukan root/source dan host output.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{error::Error, fmt};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub version: String,
    pub edition: String,
    pub target: String,
    pub mode: String,
    pub output_directory: String,
    pub source: PathBuf,
}
#[derive(Debug)]
pub struct ConfigError(pub String);
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl Error for ConfigError {}

impl Project {
    /// Menerima direktori proyek atau path berkas `.vie`.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let manifest = if path.is_dir() {
            path.join("project.vie")
        } else {
            path.to_path_buf()
        };
        let root = manifest
            .parent()
            .ok_or_else(|| ConfigError("path manifest tidak memiliki direktori induk".into()))?
            .to_path_buf();
        let text = std::fs::read_to_string(&manifest)
            .map_err(|e| ConfigError(format!("gagal membaca {}: {e}", manifest.display())))?;
        let values = parse(&text)?;
        let name = get(&values, "project.name")?;
        let version = values
            .get("project.version")
            .cloned()
            .unwrap_or_else(|| "0.1.0".into());
        let edition = values
            .get("project.edition")
            .cloned()
            .unwrap_or_else(|| "2027".into());
        let target = values
            .get("build.target")
            .cloned()
            .unwrap_or_else(|| "host".into());
        let mode = values
            .get("build.mode")
            .cloned()
            .unwrap_or_else(|| "debug".into());
        if target != "host" {
            return Err(ConfigError(format!(
                "target '{target}' belum didukung; hanya 'host' tersedia"
            )));
        }
        if !matches!(mode.as_str(), "debug" | "release") {
            return Err(ConfigError(format!("mode build tidak dikenal: {mode}")));
        }
        let output_directory = values
            .get("output.directory")
            .cloned()
            .unwrap_or_else(|| "build".into());
        let output_path = Path::new(&output_directory);
        if output_path.is_absolute()
            || output_path
                .components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
            || output_path
                .components()
                .next()
                .is_some_and(|c| c.as_os_str() == "src")
        {
            return Err(ConfigError(
                "output.directory harus path relatif yang tetap di dalam proyek".into(),
            ));
        }
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(ConfigError(
                "project.name hanya boleh huruf ASCII, angka, '_' atau '-'".into(),
            ));
        }
        let source = root.join("src/main.un");
        if !source.is_file() {
            return Err(ConfigError(format!(
                "source entry tidak ditemukan: {}",
                source.display()
            )));
        }
        Ok(Self {
            root,
            name,
            version,
            edition,
            target,
            mode,
            output_directory,
            source,
        })
    }
    pub fn output(&self) -> PathBuf {
        self.root.join(&self.output_directory).join(&self.name)
    }
}
fn get(m: &BTreeMap<String, String>, key: &str) -> Result<String, ConfigError> {
    m.get(key)
        .cloned()
        .ok_or_else(|| ConfigError(format!("konfigurasi wajib tidak ada: [{key}]")))
}
fn parse(text: &str) -> Result<BTreeMap<String, String>, ConfigError> {
    let mut section = String::new();
    let mut map = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_owned();
            if !matches!(section.as_str(), "project" | "build" | "output") {
                return Err(ConfigError(format!(
                    "section tidak dikenal di baris {}: {section}",
                    i + 1
                )));
            }
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(ConfigError(format!(
                "diharapkan key = value pada baris {}",
                i + 1
            )));
        };
        let key = format!("{}.{}", section, k.trim());
        let allowed = match section.as_str() {
            "project" => matches!(k.trim(), "name" | "version" | "edition"),
            "build" => matches!(k.trim(), "target" | "mode"),
            "output" => k.trim() == "directory",
            _ => false,
        };
        if !allowed {
            return Err(ConfigError(format!(
                "key konfigurasi tidak dikenal pada baris {}: {key}",
                i + 1
            )));
        }
        let value = v.trim().trim_matches('"').to_owned();
        if section.is_empty() || value.is_empty() {
            return Err(ConfigError(format!(
                "key/value kosong pada baris {}",
                i + 1
            )));
        }
        if map.insert(key.clone(), value).is_some() {
            return Err(ConfigError(format!("key ganda: {key}")));
        }
    }
    Ok(map)
}

/// Membaca graph import `.un` secara rekursif di dalam root yang diizinkan.
/// Intrinsik `mtk` dan stream native adalah modul builtin; modul lain harus berupa file source.
pub fn load_sources(entry: &Path, root: &Path) -> Result<vie_syntax::Program, ConfigError> {
    use std::collections::HashSet;
    let root = root
        .canonicalize()
        .map_err(|e| ConfigError(format!("root source tidak valid: {e}")))?;
    let entry = entry
        .canonicalize()
        .map_err(|e| ConfigError(format!("entry source tidak ditemukan: {e}")))?;
    if !entry.starts_with(&root) {
        return Err(ConfigError(
            "entry source berada di luar root proyek".into(),
        ));
    }
    let mut seen = HashSet::new();
    let mut merged: Option<vie_syntax::Program> = None;
    visit(&entry, &root, &mut seen, &mut merged)?;
    merged.ok_or_else(|| ConfigError("graph source kosong".into()))
}
fn visit(
    path: &Path,
    root: &Path,
    seen: &mut std::collections::HashSet<PathBuf>,
    merged: &mut Option<vie_syntax::Program>,
) -> Result<(), ConfigError> {
    let path = path
        .canonicalize()
        .map_err(|e| ConfigError(format!("source tidak ditemukan {}: {e}", path.display())))?;
    if !path.starts_with(root) {
        return Err(ConfigError(format!(
            "import keluar dari root source: {}",
            path.display()
        )));
    }
    if !seen.insert(path.clone()) {
        return Ok(());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| ConfigError(format!("gagal membaca {}: {e}", path.display())))?;
    let mut parsed =
        vie_syntax::parse(&text).map_err(|e| ConfigError(format!("{}: {e}", path.display())))?;
    let imports = std::mem::take(&mut parsed.imports);
    if let Some(graph) = merged.as_mut() {
        graph.functions.extend(parsed.functions);
    } else {
        *merged = Some(parsed);
    }
    for import in imports {
        if matches!(import.as_str(), "mtk" | "streaming") {
            continue;
        }
        let candidate = if import.contains('/') || import.ends_with(".un") {
            PathBuf::from(&import)
        } else {
            let mut p = PathBuf::new();
            for part in import.split('.') {
                if part.is_empty() || part == ".." {
                    return Err(ConfigError(format!("nama modul tidak aman: {import}")));
                }
                p.push(part)
            }
            p.set_extension("un");
            p
        };
        if candidate.is_absolute()
            || candidate
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(ConfigError(format!(
                "import harus relatif dan tidak boleh keluar proyek: {import}"
            )));
        }
        let child = path.parent().unwrap_or(root).join(candidate);
        visit(&child, root, seen, merged)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_project_and_host_target() {
        let d = std::env::temp_dir().join(format!("vie-project-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(d.join("src"));
        std::fs::write(
            d.join("project.vie"),
            r#"[project]
name = "demo"
[build]
target = "host"
mode = "debug"
"#,
        )
        .unwrap();
        std::fs::write(d.join("src/main.un"), "fungsi utama() hasil void {}").unwrap();
        let p = Project::load(&d).unwrap();
        assert_eq!(p.name, "demo");
        assert_eq!(p.output(), d.join("build/demo"));
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn resolves_local_module_imports() {
        let d = std::env::temp_dir().join(format!("vie-modules-{}", std::process::id()));
        let _ = std::fs::create_dir_all(d.join("src"));
        std::fs::write(
            d.join("src/main.un"),
            "masukan <bantu> fungsi utama() hasil void { vout(bantu()) }",
        )
        .unwrap();
        std::fs::write(
            d.join("src/bantu.un"),
            "fungsi bantu() hasil i32 { kembalikan 42 }",
        )
        .unwrap();
        let program = load_sources(&d.join("src/main.un"), &d.join("src")).unwrap();
        assert_eq!(program.functions.len(), 2);
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn output_cannot_escape_or_remove_source_tree() {
        for directory in ["../outside", "src", "."] {
            let d = std::env::temp_dir().join(format!(
                "vie-project-output-{}-{}",
                std::process::id(),
                directory.replace('/', "_")
            ));
            let _ = std::fs::create_dir_all(d.join("src"));
            std::fs::write(
                d.join("project.vie"),
                format!("[project]\nname = \"demo\"\n[output]\ndirectory = \"{directory}\"\n"),
            )
            .unwrap();
            std::fs::write(d.join("src/main.un"), "").unwrap();
            assert!(
                Project::load(&d)
                    .unwrap_err()
                    .0
                    .contains("output.directory")
            );
            let _ = std::fs::remove_dir_all(d);
        }
    }
    #[test]
    fn cross_target_is_rejected() {
        let d = std::env::temp_dir().join(format!("vie-project-cross-{}", std::process::id()));
        let _ = std::fs::create_dir_all(d.join("src"));
        std::fs::write(
            d.join("project.vie"),
            r#"[project]
name = "demo"
[build]
target = "x86_64-unknown-linux-gnu"
"#,
        )
        .unwrap();
        std::fs::write(d.join("src/main.un"), "").unwrap();
        assert!(Project::load(&d).unwrap_err().0.contains("hanya 'host'"));
        let _ = std::fs::remove_dir_all(d);
    }
}
