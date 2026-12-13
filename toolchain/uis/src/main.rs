use std::path::PathBuf;
use uis::{create_distribution, detect_host, install, repair, uninstall, upgrade, verify_install};
fn usage() -> ! {
    eprintln!(
        "UIS local installer\n  uis detect\n  uis manifest DIST VERSION TARGET\n  uis install DIST PREFIX\n  uis upgrade DIST PREFIX\n  uis repair DIST PREFIX\n  uis verify PREFIX\n  uis uninstall PREFIX\nPlatform support is limited to the running host; other targets are not claimed as tested."
    );
    std::process::exit(2)
}
fn main() {
    if let Err(e) = run() {
        eprintln!("uis: {e}");
        std::process::exit(1)
    }
}
fn run() -> Result<(), String> {
    let mut a = std::env::args().skip(1);
    let cmd = a.next().unwrap_or_else(|| usage());
    match cmd.as_str() {
        "detect" => {
            if a.next().is_some() {
                return Err("detect takes no arguments".into());
            }
            let h = detect_host();
            println!(
                "OS: {}\nArchitecture: {}\nTarget: {}\nLocale: {}",
                h.os, h.architecture, h.target, h.locale
            );
        }
        "manifest" => {
            let root = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let version = a.next().unwrap_or_else(|| usage());
            let target = a.next().unwrap_or_else(|| usage());
            if a.next().is_some() {
                return Err("manifest takes DIST VERSION TARGET".into());
            }
            let m = create_distribution(&root, &version, &target).map_err(|e| e.to_string())?;
            println!(
                "manifest ready: {} files, {} {}",
                m.files.len(),
                m.version,
                m.target
            );
        }
        "install" | "upgrade" | "repair" => {
            let dist = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            let prefix = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            if a.next().is_some() {
                return Err(format!("{cmd} takes DIST PREFIX"));
            }
            match cmd.as_str() {
                "install" => install(&dist, &prefix),
                "upgrade" => upgrade(&dist, &prefix),
                _ => repair(&dist, &prefix),
            }
            .map_err(|e| e.to_string())?;
            println!("{cmd} verified at {}", prefix.display());
        }
        "verify" => {
            let prefix = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            if a.next().is_some() {
                return Err("verify takes PREFIX".into());
            }
            let m = verify_install(&prefix).map_err(|e| e.to_string())?;
            println!("verified {} {} ({})", m.version, m.target, m.files.len());
        }
        "uninstall" => {
            let prefix = PathBuf::from(a.next().unwrap_or_else(|| usage()));
            if a.next().is_some() {
                return Err("uninstall takes PREFIX".into());
            }
            uninstall(&prefix).map_err(|e| e.to_string())?;
            println!("uninstalled from {}", prefix.display());
        }
        _ => usage(),
    }
    Ok(())
}
