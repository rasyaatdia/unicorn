//! Local Unicorn Installer System (UIS): host-specific, integrity checked installs.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TX: AtomicU64 = AtomicU64::new(0);
const MANIFEST: &str = "uis.vmd";
const INSTALLED: &str = "installed.vmd";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UisError(pub String);
impl fmt::Display for UisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for UisError {}
fn err(message: impl Into<String>) -> UisError {
    UisError(message.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostInfo {
    pub os: String,
    pub architecture: String,
    pub target: String,
    pub locale: String,
}
pub fn detect_host() -> HostInfo {
    let os = std::env::consts::OS.to_owned();
    let architecture = if cfg!(all(target_arch = "arm", target_feature = "v7")) {
        "armv7".to_owned()
    } else {
        std::env::consts::ARCH.to_owned()
    };
    let target = target_for(&os, &architecture)
        .unwrap_or_else(|| format!("{architecture}-{os}-unsupported"));
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_else(|_| "C".into());
    HostInfo {
        os,
        architecture,
        target,
        locale,
    }
}
pub fn target_for(os: &str, arch: &str) -> Option<String> {
    let cpu = match arch {
        "aarch64" => "aarch64",
        "armv7" => "armv7",
        "x86_64" => "x86_64",
        "x86" | "i686" => "i686",
        "riscv64" => "riscv64",
        "riscv32" => "riscv32",
        _ => return None,
    };
    let platform = match os {
        "android" => "android",
        "linux" => "linux-gnu",
        "windows" => "windows-msvc",
        "macos" => "apple-darwin",
        _ => return None,
    };
    Some(format!("{cpu}-{platform}"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallManifest {
    pub format: u32,
    pub version: String,
    pub target: String,
    pub files: BTreeMap<String, String>,
}
impl InstallManifest {
    pub fn encode(&self) -> String {
        let mut output = format!(
            "format = {}\nversion = \"{}\"\ntarget = \"{}\"\n",
            self.format,
            escape(&self.version),
            escape(&self.target)
        );
        for (path, digest) in &self.files {
            output.push_str(&format!("file.{} = \"{}\"\n", path, digest));
        }
        output
    }
    pub fn decode(text: &str) -> Result<Self, UisError> {
        let mut format = None;
        let mut version = None;
        let mut target = None;
        let mut files = BTreeMap::new();
        for (line_no, raw) in text.lines().enumerate() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((key, raw_value)) = line.split_once('=') else {
                return Err(err(format!(
                    "manifest: expected key=value on line {}",
                    line_no + 1
                )));
            };
            let key = key.trim();
            let value = unquote(raw_value.trim()).ok_or_else(|| {
                err(format!(
                    "manifest: invalid quoted value on line {}",
                    line_no + 1
                ))
            })?;
            match key {
                "format" => {
                    format = Some(
                        value
                            .parse::<u32>()
                            .map_err(|_| err("manifest: invalid format"))?,
                    )
                }
                "version" => version = Some(value),
                "target" => target = Some(value),
                _ if key.starts_with("file.") => {
                    let rel = &key[5..];
                    validate_relative(rel)?;
                    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                        return Err(err(format!("manifest: invalid sha256 for {rel}")));
                    }
                    if files
                        .insert(rel.to_owned(), value.to_ascii_lowercase())
                        .is_some()
                    {
                        return Err(err(format!("manifest: duplicate path {rel}")));
                    }
                }
                _ => return Err(err(format!("manifest: unknown key {key}"))),
            }
        }
        let result = Self {
            format: format.ok_or_else(|| err("manifest missing format"))?,
            version: version.ok_or_else(|| err("manifest missing version"))?,
            target: target.ok_or_else(|| err("manifest missing target"))?,
            files,
        };
        if result.format != 1 {
            return Err(err(format!(
                "unsupported manifest format {}",
                result.format
            )));
        }
        parse_version(&result.version)?;
        if result.target.is_empty()
            || !result
                .target
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            || result.files.is_empty()
        {
            return Err(err("manifest target and file list must be non-empty"));
        }
        Ok(result)
    }
}
fn escape(input: &str) -> String {
    input.replace('\\', "\\\\").replace('"', "\\\"")
}
fn unquote(input: &str) -> Option<String> {
    if input.starts_with('"') && input.ends_with('"') && input.len() >= 2 {
        let mut out = String::new();
        let mut chars = input[1..input.len() - 1].chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next()? {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => {
                        out.push('\\');
                        out.push(other);
                    }
                }
            } else {
                out.push(ch);
            }
        }
        Some(out)
    } else {
        Some(input.to_owned())
    }
}
fn validate_relative(raw: &str) -> Result<(), UisError> {
    let path = Path::new(raw);
    if raw.is_empty()
        || raw
            .chars()
            .any(|c| c.is_control() || c == '#' || c == '=' || c == '\\')
        || path.is_absolute()
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(err(format!("unsafe install path: {raw}")));
    }
    Ok(())
}
fn safe_path(root: &Path, rel: &str) -> Result<PathBuf, UisError> {
    validate_relative(rel)?;
    Ok(root.join(rel))
}
fn reject_path_chain(root: &Path, rel: &str) -> Result<(), UisError> {
    validate_relative(rel)?;
    reject_symlink(root)?;
    let mut current = root.to_path_buf();
    for component in Path::new(rel).components() {
        current.push(component.as_os_str());
        reject_symlink(&current)?;
    }
    Ok(())
}
fn reject_symlink(path: &Path) -> Result<(), UisError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(err(format!("symlink is not allowed: {}", path.display())))
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(err(format!("{}: {e}", path.display()))),
    }
}
fn collect_files(root: &Path) -> Result<Vec<PathBuf>, UisError> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), UisError> {
        for entry in fs::read_dir(dir).map_err(|e| err(format!("{}: {e}", dir.display())))? {
            let entry = entry.map_err(|e| err(e.to_string()))?;
            let path = entry.path();
            let meta = entry.file_type().map_err(|e| err(e.to_string()))?;
            if meta.is_symlink() {
                return Err(err(format!(
                    "distribution may not contain symlink {}",
                    path.display()
                )));
            }
            if meta.is_dir() {
                walk(root, &path, out)?;
            } else if meta.is_file() {
                out.push(
                    path.strip_prefix(root)
                        .map_err(|e| err(e.to_string()))?
                        .to_path_buf(),
                );
            } else {
                return Err(err(format!(
                    "unsupported distribution entry {}",
                    path.display()
                )));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, root, &mut out)?;
    out.sort();
    Ok(out)
}

/// Create a distribution manifest from all regular files under the distribution root.
pub fn create_distribution(
    root: &Path,
    version: &str,
    target: &str,
) -> Result<InstallManifest, UisError> {
    parse_version(version)?;
    if !root.is_dir() {
        return Err(err(format!(
            "distribution directory does not exist: {}",
            root.display()
        )));
    }
    let mut files = BTreeMap::new();
    for rel in collect_files(root)? {
        let rel_string = rel.to_string_lossy().replace('\\', "/");
        if rel_string == MANIFEST {
            continue;
        }
        files.insert(rel_string, sha256_file(&root.join(rel))?);
    }
    if files.is_empty() {
        return Err(err("distribution contains no payload files"));
    }
    let manifest = InstallManifest {
        format: 1,
        version: version.into(),
        target: target.into(),
        files,
    };
    fs::write(root.join(MANIFEST), manifest.encode())
        .map_err(|e| err(format!("write distribution manifest: {e}")))?;
    Ok(manifest)
}
pub fn load_distribution(root: &Path) -> Result<InstallManifest, UisError> {
    let path = root.join(MANIFEST);
    let text =
        fs::read_to_string(&path).map_err(|e| err(format!("read {}: {e}", path.display())))?;
    let manifest = InstallManifest::decode(&text)?;
    verify_files(root, &manifest)?;
    let listed: BTreeSet<_> = manifest.files.keys().cloned().collect();
    let actual: BTreeSet<_> = collect_files(root)?
        .into_iter()
        .filter_map(|p| {
            let s = p.to_string_lossy().replace('\\', "/");
            (s != MANIFEST).then_some(s)
        })
        .collect();
    if listed != actual {
        return Err(err("distribution payload differs from its manifest"));
    }
    Ok(manifest)
}
fn verify_files(root: &Path, manifest: &InstallManifest) -> Result<(), UisError> {
    for (rel, expected) in &manifest.files {
        let path = safe_path(root, rel)?;
        reject_path_chain(root, rel)?;
        let actual = sha256_file(&path).map_err(|e| err(format!("verify {rel}: {e}")))?;
        if &actual != expected {
            return Err(err(format!(
                "integrity mismatch for {rel}: expected {expected}, got {actual}"
            )));
        }
    }
    Ok(())
}
pub fn verify_install(prefix: &Path) -> Result<InstallManifest, UisError> {
    recover_transactions(prefix)?;
    let path = prefix.join(".uis").join(INSTALLED);
    let text = fs::read_to_string(&path).map_err(|e| {
        err(format!(
            "no valid UIS installation at {}: {e}",
            prefix.display()
        ))
    })?;
    let manifest = InstallManifest::decode(&text)?;
    verify_files(prefix, &manifest)?;
    Ok(manifest)
}
fn target_matches(manifest: &InstallManifest) -> Result<(), UisError> {
    let host = detect_host();
    if manifest.target != host.target {
        return Err(err(format!(
            "distribution target {} does not match host {} ({}/{})",
            manifest.target, host.target, host.os, host.architecture
        )));
    }
    Ok(())
}
pub fn install(distribution: &Path, prefix: &Path) -> Result<(), UisError> {
    recover_transactions(prefix)?;
    if prefix.join(".uis").join(INSTALLED).exists() {
        return Err(err(
            "UIS installation already exists; use upgrade or repair",
        ));
    }
    let manifest = load_distribution(distribution)?;
    target_matches(&manifest)?;
    apply(distribution, prefix, &manifest, None)
}
pub fn upgrade(distribution: &Path, prefix: &Path) -> Result<(), UisError> {
    let old = verify_install(prefix)?;
    let new = load_distribution(distribution)?;
    target_matches(&new)?;
    if old.target != new.target {
        return Err(err("upgrade cannot change target"));
    }
    if compare_version(&new.version, &old.version)? != std::cmp::Ordering::Greater {
        return Err(err("upgrade requires a strictly newer version"));
    }
    apply(distribution, prefix, &new, Some(&old))
}
pub fn repair(distribution: &Path, prefix: &Path) -> Result<(), UisError> {
    let old = read_installed(prefix)?;
    let source = load_distribution(distribution)?;
    target_matches(&source)?;
    if old.version != source.version || old.target != source.target {
        return Err(err("repair source must match installed version and target"));
    }
    apply(distribution, prefix, &source, Some(&old))
}
fn read_installed(prefix: &Path) -> Result<InstallManifest, UisError> {
    recover_transactions(prefix)?;
    let path = prefix.join(".uis").join(INSTALLED);
    let text = fs::read_to_string(path).map_err(|e| err(format!("no UIS installation: {e}")))?;
    InstallManifest::decode(&text)
}
fn ensure_parent_dirs(root: &Path, rel: &str) -> Result<PathBuf, UisError> {
    validate_relative(rel)?;
    let mut current = root.to_path_buf();
    let parts: Vec<_> = Path::new(rel).components().collect();
    for part in parts.iter().take(parts.len().saturating_sub(1)) {
        current.push(part.as_os_str());
        reject_symlink(&current)?;
        if current.exists() {
            if !current.is_dir() {
                return Err(err(format!(
                    "parent is not a directory: {}",
                    current.display()
                )));
            }
        } else {
            fs::create_dir(&current)
                .map_err(|e| err(format!("create {}: {e}", current.display())))?;
        }
    }
    Ok(root.join(rel))
}
fn atomic_write(path: &Path, contents: &str) -> Result<(), UisError> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, contents)
        .map_err(|e| err(format!("write {}: {e}", temporary.display())))?;
    fs::rename(&temporary, path).map_err(|e| err(format!("commit {}: {e}", path.display())))
}
fn rollback_transaction(prefix: &Path, tx: &Path) -> Result<bool, UisError> {
    if !tx.join("started").exists() {
        fs::remove_dir_all(tx).map_err(|e| err(format!("remove incomplete transaction: {e}")))?;
        return Ok(false);
    }
    let new = InstallManifest::decode(
        &fs::read_to_string(tx.join("new.vmd"))
            .map_err(|e| err(format!("read transaction manifest: {e}")))?,
    )?;
    let uis_dir = prefix.join(".uis");
    let installed_path = uis_dir.join(INSTALLED);
    // This marker is written only after every payload mutation. It distinguishes an
    // interrupted repair (whose old/new manifests can be identical) from a commit.
    if tx.join("payload-applied").is_file() && verify_files(prefix, &new).is_ok() {
        atomic_write(&installed_path, &new.encode())?;
        fs::remove_dir_all(tx)
            .map_err(|e| err(format!("finish committed transaction cleanup: {e}")))?;
        return Ok(true);
    }
    // Payload was not fully applied: restore the previous owned payload.
    for rel in new.files.keys() {
        reject_path_chain(prefix, rel)?;
        let dest = safe_path(prefix, rel)?;
        if dest.exists() {
            if !dest.is_file() {
                return Err(err(format!("cannot roll back non-file {}", dest.display())));
            }
            fs::remove_file(&dest)
                .map_err(|e| err(format!("rollback remove {}: {e}", dest.display())))?;
        }
    }
    let old_path = tx.join("old.vmd");
    if old_path.is_file() {
        let old_text = fs::read_to_string(&old_path)
            .map_err(|e| err(format!("read previous manifest: {e}")))?;
        let old = InstallManifest::decode(&old_text)?;
        for rel in old.files.keys() {
            let saved = safe_path(&tx.join("backup"), rel)?;
            if !saved.is_file() {
                continue;
            }
            reject_path_chain(prefix, rel)?;
            let dest = ensure_parent_dirs(prefix, rel)?;
            if dest.exists() {
                if !dest.is_file() {
                    return Err(err(format!(
                        "cannot restore over non-file {}",
                        dest.display()
                    )));
                }
                fs::remove_file(&dest)
                    .map_err(|e| err(format!("rollback replace {}: {e}", dest.display())))?;
            }
            fs::copy(&saved, &dest).map_err(|e| err(format!("restore {}: {e}", dest.display())))?;
        }
        atomic_write(&installed_path, &old_text)?;
    } else {
        if installed_path.exists() {
            fs::remove_file(&installed_path)
                .map_err(|e| err(format!("rollback install manifest: {e}")))?;
        }
    }
    fs::remove_dir_all(tx).map_err(|e| err(format!("remove rolled back transaction: {e}")))?;
    Ok(false)
}
fn recover_transactions(prefix: &Path) -> Result<(), UisError> {
    let uis_dir = prefix.join(".uis");
    reject_symlink(prefix)?;
    reject_symlink(&uis_dir)?;
    if !uis_dir.is_dir() {
        return Ok(());
    }
    let entries =
        fs::read_dir(&uis_dir).map_err(|e| err(format!("scan installer transactions: {e}")))?;
    for entry in entries {
        let entry = entry.map_err(|e| err(e.to_string()))?;
        if !entry.file_type().map_err(|e| err(e.to_string()))?.is_dir()
            || !entry.file_name().to_string_lossy().starts_with("txn-")
        {
            continue;
        }
        let tx = entry.path();
        reject_symlink(&tx)?;
        rollback_transaction(prefix, &tx)?;
    }
    Ok(())
}
fn apply(
    distribution: &Path,
    prefix: &Path,
    new: &InstallManifest,
    old: Option<&InstallManifest>,
) -> Result<(), UisError> {
    recover_transactions(prefix)?;
    verify_files(distribution, new)?;
    fs::create_dir_all(prefix)
        .map_err(|e| err(format!("create prefix {}: {e}", prefix.display())))?;
    reject_symlink(prefix)?;
    let uis_dir = prefix.join(".uis");
    reject_symlink(&uis_dir)?;
    fs::create_dir_all(&uis_dir).map_err(|e| err(e.to_string()))?;
    let id = NEXT_TX.fetch_add(1, Ordering::Relaxed);
    let tx = uis_dir.join(format!("txn-{}-{id}", std::process::id()));
    fs::create_dir(&tx).map_err(|e| err(format!("create transaction: {e}")))?;
    let payload = tx.join("payload");
    let backup = tx.join("backup");
    fs::create_dir(&payload).map_err(|e| err(e.to_string()))?;
    fs::create_dir(&backup).map_err(|e| err(e.to_string()))?;
    let result = (|| {
        for rel in new.files.keys() {
            let src = safe_path(distribution, rel)?;
            let dst = safe_path(&payload, rel)?;
            fs::create_dir_all(dst.parent().ok_or_else(|| err("invalid staging path"))?)
                .map_err(|e| err(e.to_string()))?;
            fs::copy(src, dst).map_err(|e| err(format!("stage {rel}: {e}")))?;
        }
        let old_paths: BTreeSet<String> = old
            .map(|m| m.files.keys().cloned().collect())
            .unwrap_or_default();
        let new_paths: BTreeSet<String> = new.files.keys().cloned().collect();
        let all: BTreeSet<String> = old_paths.union(&new_paths).cloned().collect();
        for rel in &all {
            let dest = safe_path(prefix, rel)?;
            reject_path_chain(prefix, rel)?;
            if dest.exists() {
                if !old_paths.contains(rel) {
                    return Err(err(format!(
                        "refusing to overwrite unowned file {}",
                        dest.display()
                    )));
                }
                if !dest.is_file() {
                    return Err(err(format!(
                        "managed payload is not a regular file: {}",
                        dest.display()
                    )));
                }
                let saved = safe_path(&backup, rel)?;
                fs::create_dir_all(saved.parent().ok_or_else(|| err("invalid backup path"))?)
                    .map_err(|e| err(e.to_string()))?;
                fs::copy(&dest, &saved)
                    .map_err(|e| err(format!("backup {}: {e}", dest.display())))?;
            }
        }
        if let Some(old) = old {
            fs::write(tx.join("old.vmd"), old.encode())
                .map_err(|e| err(format!("stage old manifest: {e}")))?;
        }
        fs::write(tx.join("new.vmd"), new.encode())
            .map_err(|e| err(format!("stage new manifest: {e}")))?;
        // This marker is created only after staging/backups are complete; recovery treats it as mutation intent.
        fs::write(tx.join("started"), b"1").map_err(|e| err(format!("start transaction: {e}")))?;
        for rel in new.files.keys() {
            let staged = safe_path(&payload, rel)?;
            let dest = ensure_parent_dirs(prefix, rel)?;
            if dest.exists() {
                fs::remove_file(&dest)
                    .map_err(|e| err(format!("replace {}: {e}", dest.display())))?;
            }
            fs::rename(&staged, &dest).map_err(|e| err(format!("install {rel}: {e}")))?;
        }
        for rel in old_paths.difference(&new_paths) {
            let dest = safe_path(prefix, rel)?;
            if dest.exists() {
                fs::remove_file(&dest).map_err(|e| err(format!("remove obsolete {rel}: {e}")))?;
            }
        }
        fs::write(tx.join("payload-applied"), b"1")
            .map_err(|e| err(format!("mark payload applied: {e}")))?;
        atomic_write(&uis_dir.join(INSTALLED), &new.encode())?;
        Ok(())
    })();
    match result {
        Ok(()) => {
            let _ = fs::remove_dir_all(&tx);
            Ok(())
        }
        Err(error) => {
            let committed =
                tx.join("payload-applied").is_file() && verify_files(prefix, new).is_ok();
            match rollback_transaction(prefix, &tx) {
                Ok(_) if committed => Ok(()),
                Ok(_) => {
                    if old.is_none() {
                        let _ = fs::remove_dir(&uis_dir);
                    }
                    Err(error)
                }
                Err(rollback) => Err(err(format!(
                    "{error}; transaction recovery pending: {rollback}"
                ))),
            }
        }
    }
}

pub fn uninstall(prefix: &Path) -> Result<(), UisError> {
    recover_transactions(prefix)?;
    let manifest = read_installed(prefix)?;
    for rel in manifest.files.keys() {
        let path = safe_path(prefix, rel)?;
        reject_path_chain(prefix, rel)?;
        if path.exists() {
            if !path.is_file() {
                return Err(err(format!(
                    "refusing to remove non-file {}",
                    path.display()
                )));
            }
            fs::remove_file(&path).map_err(|e| err(format!("remove {}: {e}", path.display())))?;
        }
    }
    let meta = prefix.join(".uis");
    let _ = fs::remove_file(meta.join(INSTALLED));
    let _ = fs::remove_dir(meta);
    prune_empty_dirs(prefix)?;
    Ok(())
}
fn prune_empty_dirs(root: &Path) -> Result<(), UisError> {
    fn walk(path: &Path) -> Result<bool, UisError> {
        let mut empty = true;
        for entry in fs::read_dir(path).map_err(|e| err(e.to_string()))? {
            let entry = entry.map_err(|e| err(e.to_string()))?;
            let p = entry.path();
            if entry.file_type().map_err(|e| err(e.to_string()))?.is_dir() {
                if walk(&p)? {
                    fs::remove_dir(&p).map_err(|e| err(e.to_string()))?;
                } else {
                    empty = false;
                }
            } else {
                empty = false;
            }
        }
        Ok(empty)
    }
    let _ = walk(root)?;
    Ok(())
}
fn parse_version(value: &str) -> Result<(u64, u64, u64), UisError> {
    let parts: Vec<_> = value.split('.').collect();
    if parts.len() != 3 {
        return Err(err(format!(
            "invalid version {value}; expected MAJOR.MINOR.PATCH"
        )));
    }
    let mut nums = Vec::new();
    for p in parts {
        if p.is_empty() || (p.len() > 1 && p.starts_with('0')) {
            return Err(err(format!("invalid semantic version {value}")));
        }
        nums.push(
            p.parse::<u64>()
                .map_err(|_| err(format!("invalid semantic version {value}")))?,
        );
    }
    Ok((nums[0], nums[1], nums[2]))
}
fn compare_version(a: &str, b: &str) -> Result<std::cmp::Ordering, UisError> {
    Ok(parse_version(a)?.cmp(&parse_version(b)?))
}
fn sha256_file(path: &Path) -> Result<String, UisError> {
    let bytes = fs::read(path).map_err(|e| err(format!("{}: {e}", path.display())))?;
    Ok(sha256(&bytes))
}

// Small dependency-free SHA-256 implementation so the installer remains standalone.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut msg = data.to_vec();
    let bit_len = (msg.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0)
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, b) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes(b.try_into().unwrap())
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1)
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut q) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = q
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            q = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2)
        }
        for (i, v) in [a, b, c, d, e, f, g, q].iter().enumerate() {
            h[i] = h[i].wrapping_add(*v)
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(label: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "uis-{label}-{}-{}",
            std::process::id(),
            NEXT_TX.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }
    fn distribution(root: &Path, version: &str, target: &str, files: &[(&str, &[u8])]) {
        for (path, data) in files {
            let p = root.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, data).unwrap()
        }
        create_distribution(root, version, target).unwrap();
    }
    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
    }
    #[test]
    fn host_detection_maps_android_architecture() {
        assert_eq!(
            target_for("android", "aarch64").as_deref(),
            Some("aarch64-android")
        );
        assert_eq!(
            target_for("windows", "x86_64").as_deref(),
            Some("x86_64-windows-msvc")
        );
        assert_eq!(
            target_for("linux", "armv7").as_deref(),
            Some("armv7-linux-gnu")
        );
        assert!(
            target_for("linux", "arm").is_none(),
            "generic ARM must not be mislabeled ARMv7"
        );
        assert!(target_for("haiku", "aarch64").is_none())
    }
    #[test]
    fn install_verify_upgrade_repair_and_uninstall() {
        let root = temp("lifecycle");
        let d1 = root.join("d1");
        let d2 = root.join("d2");
        let prefix = root.join("prefix");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        let target = detect_host().target;
        distribution(
            &d1,
            "1.0.0",
            &target,
            &[("bin/vie", b"binary-v1"), ("share/old.txt", b"old")],
        );
        install(&d1, &prefix).unwrap();
        assert_eq!(verify_install(&prefix).unwrap().version, "1.0.0");
        let exe = prefix.join("bin/vie");
        fs::write(&exe, b"corrupt").unwrap();
        assert!(verify_install(&prefix).is_err());
        repair(&d1, &prefix).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"binary-v1");
        distribution(
            &d2,
            "1.1.0",
            &target,
            &[("bin/vie", b"binary-v2"), ("share/new.txt", b"new")],
        );
        upgrade(&d2, &prefix).unwrap();
        assert_eq!(verify_install(&prefix).unwrap().version, "1.1.0");
        assert!(!prefix.join("share/old.txt").exists());
        fs::write(prefix.join("keep.txt"), b"user file").unwrap();
        uninstall(&prefix).unwrap();
        assert!(!exe.exists());
        assert_eq!(fs::read(prefix.join("keep.txt")).unwrap(), b"user file");
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn interrupted_upgrade_before_payload_marker_rolls_back_owned_files() {
        let root = temp("rollback-recovery");
        let d1 = root.join("d1");
        let d2 = root.join("d2");
        let prefix = root.join("prefix");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        let target = detect_host().target;
        distribution(
            &d1,
            "1.0.0",
            &target,
            &[("bin/vie", b"old"), ("share/old", b"old-data")],
        );
        distribution(
            &d2,
            "2.0.0",
            &target,
            &[("bin/vie", b"new"), ("share/new", b"new-data")],
        );
        install(&d1, &prefix).unwrap();
        let old = verify_install(&prefix).unwrap();
        let new = load_distribution(&d2).unwrap();
        let tx = prefix.join(".uis/txn-simulated-rollback");
        fs::create_dir_all(tx.join("backup/bin")).unwrap();
        fs::create_dir_all(tx.join("backup/share")).unwrap();
        fs::copy(prefix.join("bin/vie"), tx.join("backup/bin/vie")).unwrap();
        fs::copy(prefix.join("share/old"), tx.join("backup/share/old")).unwrap();
        fs::write(tx.join("old.vmd"), old.encode()).unwrap();
        fs::write(tx.join("new.vmd"), new.encode()).unwrap();
        fs::write(tx.join("started"), b"1").unwrap();
        fs::write(prefix.join("bin/vie"), b"partially-new").unwrap();
        fs::remove_file(prefix.join("share/old")).unwrap();
        fs::create_dir_all(prefix.join("share")).unwrap();
        fs::write(prefix.join("share/new"), b"partially-new").unwrap();

        assert_eq!(verify_install(&prefix).unwrap().version, "1.0.0");
        assert_eq!(fs::read(prefix.join("bin/vie")).unwrap(), b"old");
        assert_eq!(fs::read(prefix.join("share/old")).unwrap(), b"old-data");
        assert!(!prefix.join("share/new").exists());
        assert!(!tx.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn interrupted_upgrade_after_payload_marker_finishes_manifest_commit() {
        let root = temp("commit-recovery");
        let d1 = root.join("d1");
        let d2 = root.join("d2");
        let prefix = root.join("prefix");
        fs::create_dir_all(&d1).unwrap();
        fs::create_dir_all(&d2).unwrap();
        let target = detect_host().target;
        distribution(
            &d1,
            "1.0.0",
            &target,
            &[("bin/vie", b"old"), ("share/old", b"old-data")],
        );
        distribution(
            &d2,
            "2.0.0",
            &target,
            &[("bin/vie", b"new"), ("share/new", b"new-data")],
        );
        install(&d1, &prefix).unwrap();
        let old = verify_install(&prefix).unwrap();
        let new = load_distribution(&d2).unwrap();
        let tx = prefix.join(".uis/txn-simulated-commit");
        fs::create_dir_all(tx.join("backup/bin")).unwrap();
        fs::copy(prefix.join("bin/vie"), tx.join("backup/bin/vie")).unwrap();
        fs::write(tx.join("old.vmd"), old.encode()).unwrap();
        fs::write(tx.join("new.vmd"), new.encode()).unwrap();
        fs::write(tx.join("started"), b"1").unwrap();
        fs::write(tx.join("payload-applied"), b"1").unwrap();
        fs::write(prefix.join("bin/vie"), b"new").unwrap();
        fs::remove_file(prefix.join("share/old")).unwrap();
        fs::write(prefix.join("share/new"), b"new-data").unwrap();

        assert_eq!(verify_install(&prefix).unwrap().version, "2.0.0");
        assert_eq!(fs::read(prefix.join("bin/vie")).unwrap(), b"new");
        assert!(!prefix.join("share/old").exists());
        assert!(!tx.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn interrupted_repair_with_identical_manifest_rolls_back_partial_work() {
        let root = temp("repair-recovery");
        let dist = root.join("dist");
        let prefix = root.join("prefix");
        fs::create_dir_all(&dist).unwrap();
        distribution(
            &dist,
            "1.0.0",
            &detect_host().target,
            &[("bin/vie", b"healthy")],
        );
        install(&dist, &prefix).unwrap();
        let manifest = verify_install(&prefix).unwrap();
        fs::write(prefix.join("bin/vie"), b"corrupt-before-repair").unwrap();
        let tx = prefix.join(".uis/txn-simulated-repair");
        fs::create_dir_all(tx.join("backup/bin")).unwrap();
        fs::copy(prefix.join("bin/vie"), tx.join("backup/bin/vie")).unwrap();
        fs::write(tx.join("old.vmd"), manifest.encode()).unwrap();
        fs::write(tx.join("new.vmd"), manifest.encode()).unwrap();
        fs::write(tx.join("started"), b"1").unwrap();
        fs::write(prefix.join("bin/vie"), b"partially-repaired").unwrap();

        assert!(verify_install(&prefix).is_err());
        assert_eq!(
            fs::read(prefix.join("bin/vie")).unwrap(),
            b"corrupt-before-repair"
        );
        assert!(!tx.exists());
        repair(&dist, &prefix).unwrap();
        assert_eq!(fs::read(prefix.join("bin/vie")).unwrap(), b"healthy");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn incompatible_and_tampered_distributions_are_rejected() {
        let root = temp("invalid");
        let d = root.join("dist");
        let p = root.join("prefix");
        fs::create_dir_all(&d).unwrap();
        distribution(&d, "1.0.0", "different-target", &[("bin/vie", b"x")]);
        assert!(install(&d, &p).is_err());
        assert!(!p.join(".uis/installed.vmd").exists());
        let _ = fs::remove_dir_all(root);
    }
    #[cfg(unix)]
    #[test]
    fn refuses_symlinked_install_parent() {
        use std::os::unix::fs::symlink;
        let root = temp("symlink");
        let dist = root.join("dist");
        let prefix = root.join("prefix");
        let outside = root.join("outside");
        fs::create_dir_all(&dist).unwrap();
        fs::create_dir_all(&outside).unwrap();
        distribution(
            &dist,
            "1.0.0",
            &detect_host().target,
            &[("bin/vie", b"package")],
        );
        fs::create_dir_all(&prefix).unwrap();
        symlink(&outside, prefix.join("bin")).unwrap();
        assert!(install(&dist, &prefix).is_err());
        assert!(!outside.join("vie").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_unowned_file_overwrite_and_manifest_path_escape() {
        let root = temp("safety");
        let d = root.join("dist");
        let p = root.join("prefix");
        fs::create_dir_all(&d).unwrap();
        distribution(
            &d,
            "1.0.0",
            &detect_host().target,
            &[("bin/vie", b"package")],
        );
        fs::create_dir_all(p.join("bin")).unwrap();
        fs::write(p.join("bin/vie"), b"user").unwrap();
        assert!(install(&d, &p).is_err());
        assert_eq!(fs::read(p.join("bin/vie")).unwrap(), b"user");
        let mut m = InstallManifest {
            format: 1,
            version: "1.0.0".into(),
            target: "t".into(),
            files: BTreeMap::from([("../escape".into(), "0".repeat(64))]),
        };
        assert!(InstallManifest::decode(&m.encode()).is_err());
        m.files.clear();
        let _ = fs::remove_dir_all(root);
    }
}
