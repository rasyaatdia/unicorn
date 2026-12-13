use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use vie_package::{Lockfile, Version, install_locked, publish, resolve, validate_lock, write_lock};
fn main() {
    if let Err(e) = run() {
        eprintln!("vpm: {e}");
        std::process::exit(1)
    }
}
fn run() -> Result<(), String> {
    let mut a = std::env::args().skip(1);
    let cmd = a.next().unwrap_or_else(|| usage());
    match cmd.as_str() {
        "init" => {
            let root = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let name = a.next().unwrap_or_else(|| usage());
            let v = a.next().unwrap_or_else(|| "0.1.0".into());
            let version = Version::parse(&v).map_err(|e| e.to_string())?;
            if root.exists() {
                return Err(format!("path sudah ada: {}", root.display()));
            }
            std::fs::create_dir_all(root.join("src")).map_err(|e| e.to_string())?;
            std::fs::write(
                root.join("package.vmd"),
                format!(
                    "[crate]\nname = \"{name}\"\nversion = \"{version}\"\nentry = \"src/lib.un\"\n"
                ),
            )
            .map_err(|e| e.to_string())?;
            std::fs::write(
                root.join("src/lib.un"),
                "fungsi salam() hasil i32 { kembalikan 42 }\n",
            )
            .map_err(|e| e.to_string())?;
            println!("Package dibuat: {}", root.display())
        }
        "publish" => {
            let src = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let reg = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let p = publish(&src, &reg).map_err(|e| e.to_string())?;
            println!("Terbit {}@{} sha256:{}", p.name, p.version, p.checksum)
        }
        "resolve" => {
            let project = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let reg = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let lock = resolve(&project_deps(&project)?, &reg).map_err(|e| e.to_string())?;
            write_lock(&project.join("vie.lock"), &lock).map_err(|e| e.to_string())?;
            println!("{} package terkunci", lock.packages.len())
        }
        "verify" => {
            let project = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let reg = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let lock = Lockfile::parse(
                &std::fs::read_to_string(project.join("vie.lock")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            validate_lock(&lock, &reg, &project_deps(&project)?).map_err(|e| e.to_string())?;
            println!("Lockfile valid")
        }
        "install" | "fetch" => {
            let project = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let reg = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let cache = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let lock = Lockfile::parse(
                &std::fs::read_to_string(project.join("vie.lock")).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            validate_lock(&lock, &reg, &project_deps(&project)?).map_err(|e| e.to_string())?;
            install_locked(&lock, &reg, &cache).map_err(|e| e.to_string())?;
            println!("{} package terpasang", lock.packages.len())
        }
        _ => usage(),
    }
    Ok(())
}
fn project_deps(p: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = std::fs::read_to_string(p.join("project.vie")).map_err(|e| e.to_string())?;
    let mut d = BTreeMap::new();
    let mut section = "";
    for line in text.lines() {
        let l = line.split('#').next().unwrap_or("").trim();
        if l.starts_with('[') && l.ends_with(']') {
            section = &l[1..l.len() - 1];
            continue;
        }
        if section == "dependencies"
            && let Some((k, v)) = l.split_once('=')
        {
            d.insert(k.trim().into(), v.trim().trim_matches('"').into());
        }
    }
    Ok(d)
}
fn usage() -> ! {
    eprintln!(
        "VPM local registry\n vpm init DIR NAME [VERSION]\n vpm publish PACKAGE_DIR REGISTRY_DIR\n vpm resolve PROJECT_DIR REGISTRY_DIR\n vpm verify PROJECT_DIR REGISTRY_DIR\n vpm install PROJECT_DIR REGISTRY_DIR CACHE_DIR"
    );
    std::process::exit(2)
}
