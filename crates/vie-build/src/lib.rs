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
    pub dependencies: BTreeMap<String, String>,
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
        let dependencies: BTreeMap<String, String> = values
            .iter()
            .filter_map(|(k, v)| {
                k.strip_prefix("dependencies.")
                    .map(|n| (n.to_owned(), v.clone()))
            })
            .collect();
        for requirement in dependencies.values() {
            vie_package::VersionReq::parse(requirement).map_err(|e| ConfigError(e.to_string()))?;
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
            dependencies,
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
            if !matches!(
                section.as_str(),
                "project" | "build" | "output" | "dependencies"
            ) {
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
            "dependencies" => {
                let n = k.trim();
                !n.is_empty()
                    && n.chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            }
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
/// Loads project sources and packages from a VPM cache verified by `vie.lock`.
pub fn load_project_sources(
    project: &Project,
    cache: &Path,
) -> Result<vie_syntax::Program, ConfigError> {
    use std::collections::BTreeMap;
    let lock_path = project.root.join("vie.lock");
    let lock = vie_package::Lockfile::parse(
        &std::fs::read_to_string(&lock_path)
            .map_err(|e| ConfigError(format!("dependency project memerlukan vie.lock: {e}")))?,
    )
    .map_err(|e| ConfigError(e.to_string()))?;
    let mut packages = BTreeMap::new();
    for package in &lock.packages {
        let root = cache.join(&package.name).join(package.version.to_string());
        let root = root
            .canonicalize()
            .map_err(|e| ConfigError(format!("cache package tidak ditemukan: {e}")))?;
        let actual = vie_package::tree_hash(&root).map_err(|e| ConfigError(e.to_string()))?;
        if actual != package.checksum {
            return Err(ConfigError(format!(
                "integrity cache gagal {}@{}",
                package.name, package.version
            )));
        }
        let metadata =
            vie_package::Metadata::read(&root).map_err(|e| ConfigError(e.to_string()))?;
        packages.insert(
            package.name.clone(),
            (root.clone(), root.join(metadata.entry)),
        );
    }
    for (name, requirement) in &project.dependencies {
        let Some((_, entry)) = packages.get(name) else {
            return Err(ConfigError(format!(
                "vie.lock tidak mencakup dependency {name}"
            )));
        };
        let metadata_root = entry
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| ConfigError("path package cache tidak valid".into()))?;
        let metadata =
            vie_package::Metadata::read(metadata_root).map_err(|e| ConfigError(e.to_string()))?;
        let requirement =
            vie_package::VersionReq::parse(requirement).map_err(|e| ConfigError(e.to_string()))?;
        if !requirement.matches(metadata.version) {
            return Err(ConfigError(format!(
                "versi cache {}@{} tidak memenuhi manifest",
                name, metadata.version
            )));
        }
    }
    let root = project
        .root
        .join("src")
        .canonicalize()
        .map_err(|e| ConfigError(e.to_string()))?;
    let entry = project
        .source
        .canonicalize()
        .map_err(|e| ConfigError(e.to_string()))?;
    let mut seen = std::collections::HashSet::new();
    let mut merged = None;
    visit_packages(&entry, &root, &packages, &mut seen, &mut merged)?;
    merged.ok_or_else(|| ConfigError("graph source kosong".into()))
}
fn visit_packages(
    path: &Path,
    root: &Path,
    packages: &BTreeMap<String, (PathBuf, PathBuf)>,
    seen: &mut std::collections::HashSet<PathBuf>,
    merged: &mut Option<vie_syntax::Program>,
) -> Result<(), ConfigError> {
    let path = path
        .canonicalize()
        .map_err(|e| ConfigError(format!("source tidak ditemukan {}: {e}", path.display())))?;
    if !path.starts_with(root) && !packages.values().any(|(r, _)| path.starts_with(r)) {
        return Err(ConfigError(format!(
            "import keluar dari source/cache yang diizinkan: {}",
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
        graph.structs.extend(parsed.structs);
        graph.functions.extend(parsed.functions)
    } else {
        *merged = Some(parsed)
    }
    for import in imports {
        if matches!(import.as_str(), "mtk" | "streaming") {
            continue;
        }
        if let Some((pkg, entry)) = packages.get(&import) {
            visit_packages(entry, pkg, packages, seen, merged)?;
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
            return Err(ConfigError(format!("import harus relatif: {import}")));
        }
        let child = path.parent().unwrap_or(root).join(candidate);
        let allowed = if path.starts_with(root) {
            root
        } else {
            packages
                .values()
                .find(|(r, _)| path.starts_with(r))
                .map(|(r, _)| r.as_path())
                .unwrap_or(root)
        };
        visit_packages(&child, allowed, packages, seen, merged)?;
    }
    Ok(())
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
        graph.structs.extend(parsed.structs);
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
        assert_eq!(p.target, "host");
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
    fn vpm_project_resolves_loads_and_rejects_tampered_cached_package() {
        let d = std::env::temp_dir().join(format!(
            "vie-vpm-project-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let package = d.join("package");
        let project_root = d.join("project");
        let registry = d.join("registry");
        let cache = project_root.join(".vie/packages");
        std::fs::create_dir_all(package.join("src")).unwrap();
        std::fs::create_dir_all(project_root.join("src")).unwrap();
        std::fs::write(
            package.join("package.vmd"),
            "[crate]\nname = \"sapaan\"\nversion = \"1.2.0\"\nentry = \"src/lib.un\"\n",
        )
        .unwrap();
        std::fs::write(
            package.join("src/lib.un"),
            "fungsi salam() hasil i32 { kembalikan 42 }\n",
        )
        .unwrap();
        std::fs::write(
            project_root.join("project.vie"),
            "[project]\nname = \"app\"\n[dependencies]\nsapaan = \"^1.0.0\"\n",
        )
        .unwrap();
        std::fs::write(
            project_root.join("src/main.un"),
            "masukan <sapaan>\nfungsi utama() hasil void { vout(salam()) }\n",
        )
        .unwrap();
        vie_package::publish(&package, &registry).unwrap();
        let project = Project::load(&project_root).unwrap();
        let first = vie_package::resolve(&project.dependencies, &registry).unwrap();
        let second = vie_package::resolve(&project.dependencies, &registry).unwrap();
        assert_eq!(first, second);
        vie_package::write_lock(&project_root.join("vie.lock"), &first).unwrap();
        let lock_text = std::fs::read_to_string(project_root.join("vie.lock")).unwrap();
        vie_package::validate_lock(&first, &registry, &project.dependencies).unwrap();
        vie_package::install_locked(&first, &registry, &cache).unwrap();
        let graph = load_project_sources(&project, &cache).unwrap();
        assert_eq!(graph.functions.len(), 2);
        let cached_source = cache.join("sapaan/1.2.0/src/lib.un");
        std::fs::write(
            &cached_source,
            "fungsi salam() hasil i32 { kembalikan 0 }\n",
        )
        .unwrap();
        assert!(
            load_project_sources(&project, &cache)
                .unwrap_err()
                .0
                .contains("integrity cache gagal")
        );
        assert_eq!(
            std::fs::read_to_string(project_root.join("vie.lock")).unwrap(),
            lock_text
        );
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn project_target_defaults_to_host_when_omitted() {
        let d = std::env::temp_dir().join(format!(
            "vie-project-default-target-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(
            d.join("project.vie"),
            r#"[project]
name = "default_target"
[build]
mode = "debug"
"#,
        )
        .unwrap();
        std::fs::write(d.join("src/main.un"), "fungsi utama() hasil void {}").unwrap();

        let project = Project::load(&d).unwrap();
        assert_eq!(project.target, "host");

        let _ = std::fs::remove_dir_all(d);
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
