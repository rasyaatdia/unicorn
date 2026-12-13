//! Local, reproducible package registry for Unicorn (`.vmd` metadata).
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt, fs,
    path::{Path, PathBuf},
};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageError(pub String);
impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl Error for PackageError {}
type R<T> = Result<T, PackageError>;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}
impl Version {
    pub fn parse(s: &str) -> R<Self> {
        let mut i = s.split('.');
        let v = Self {
            major: num(i.next())?,
            minor: num(i.next())?,
            patch: num(i.next())?,
        };
        if i.next().is_some() {
            return Err(PackageError(format!("versi tidak didukung: {s}")));
        }
        Ok(v)
    }
}
fn num(s: Option<&str>) -> R<u64> {
    let component = s.unwrap_or("");
    if component.is_empty()
        || !component.bytes().all(|b| b.is_ascii_digit())
        || (component.len() > 1 && component.starts_with('0'))
    {
        return Err(PackageError(
            "versi harus memakai komponen numerik major.minor.patch tanpa nol di depan".into(),
        ));
    }
    component
        .parse()
        .map_err(|_| PackageError("komponen versi melebihi batas numerik".into()))
}
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Metadata {
    pub name: String,
    pub version: Version,
    pub entry: String,
    pub dependencies: BTreeMap<String, String>,
}
impl Metadata {
    pub fn parse(t: &str) -> R<Self> {
        let (mut section, mut d) = (None::<String>, BTreeMap::new());
        for (n, line) in t.lines().enumerate() {
            let l = line.split('#').next().unwrap_or("").trim();
            if l.is_empty() {
                continue;
            }
            if l.starts_with('[') && l.ends_with(']') {
                let next = l[1..l.len() - 1].trim().to_owned();
                if !matches!(next.as_str(), "crate" | "dependencies") {
                    return Err(PackageError(format!("section .vmd tidak dikenal: {next}")));
                }
                section = Some(next);
                continue;
            }
            let (k, v) = l
                .split_once('=')
                .ok_or_else(|| PackageError(format!("baris .vmd {} harus key=value", n + 1)))?;
            let section = section.as_deref().ok_or_else(|| {
                PackageError(format!("key metadata di luar section pada baris {}", n + 1))
            })?;
            let k = k.trim();
            let v = v.trim().trim_matches('"').to_string();
            if section == "crate" && !matches!(k, "name" | "version" | "entry") {
                return Err(PackageError(format!("key [crate] tidak dikenal: {k}")));
            }
            let key = if section == "crate" {
                format!("crate.{k}")
            } else {
                format!("dependencies.{k}")
            };
            if d.insert(key.clone(), v).is_some() {
                return Err(PackageError(format!("key metadata ganda: {key}")));
            }
        }
        let name = d
            .remove("crate.name")
            .ok_or_else(|| PackageError("[crate] name wajib".into()))?;
        valid_name(&name)?;
        let version = Version::parse(
            &d.remove("crate.version")
                .ok_or_else(|| PackageError("[crate] version wajib".into()))?,
        )?;
        let entry = d.remove("crate.entry").unwrap_or("src/lib.un".into());
        safe_rel(&entry)?;
        let mut dependencies = BTreeMap::new();
        for (k, v) in d {
            if let Some(n) = k.strip_prefix("dependencies.") {
                valid_name(n)?;
                VersionReq::parse(&v)?;
                dependencies.insert(n.into(), v);
            }
        }
        Ok(Self {
            name,
            version,
            entry,
            dependencies,
        })
    }
    pub fn read(root: &Path) -> R<Self> {
        Self::parse(
            &fs::read_to_string(root.join("package.vmd"))
                .map_err(|e| PackageError(format!("baca package.vmd: {e}")))?,
        )
    }
}
fn valid_name(s: &str) -> R<()> {
    if s.is_empty()
        || !s
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        Err(PackageError(format!("nama package tidak valid: {s}")))
    } else {
        Ok(())
    }
}
fn safe_rel(s: &str) -> R<()> {
    let p = Path::new(s);
    if p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        Err(PackageError(format!("path package tidak aman: {s}")))
    } else {
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct VersionReq(String);
impl VersionReq {
    pub fn parse(s: &str) -> R<Self> {
        if s.trim().is_empty() {
            return Err(PackageError("constraint versi kosong".into()));
        }
        for component in s.split(',') {
            let part = component.trim();
            if part.is_empty() {
                return Err(PackageError(format!("constraint versi tidak lengkap: {s}")));
            }
            if part == "*" {
                continue;
            }
            let version = part
                .strip_prefix(">=")
                .or_else(|| part.strip_prefix("<="))
                .or_else(|| part.strip_prefix('>'))
                .or_else(|| part.strip_prefix('<'))
                .or_else(|| part.strip_prefix('^'))
                .or_else(|| part.strip_prefix('~'))
                .or_else(|| part.strip_prefix('='))
                .unwrap_or(part);
            if version.is_empty() || version.starts_with(['^', '~', '>', '<', '=']) {
                return Err(PackageError(format!(
                    "operator constraint versi tidak valid: {part}"
                )));
            }
            Version::parse(version)?;
        }
        Ok(Self(s.into()))
    }
    pub fn matches(&self, v: Version) -> bool {
        self.0.split(',').all(|part| {
            let s = part.trim();
            if s == "*" {
                return true;
            }
            let (op, x) = if let Some(x) = s.strip_prefix(">=") {
                (">=", x)
            } else if let Some(x) = s.strip_prefix("<=") {
                ("<=", x)
            } else if let Some(x) = s.strip_prefix('>') {
                (">", x)
            } else if let Some(x) = s.strip_prefix('<') {
                ("<", x)
            } else if let Some(x) = s.strip_prefix('^') {
                ("^", x)
            } else if let Some(x) = s.strip_prefix('~') {
                ("~", x)
            } else if let Some(x) = s.strip_prefix('=') {
                ("=", x)
            } else {
                ("=", s)
            };
            let req = match Version::parse(x) {
                Ok(v) => v,
                Err(_) => return false,
            };
            match op {
                "=" => v == req,
                ">" => v > req,
                ">=" => v >= req,
                "<" => v < req,
                "<=" => v <= req,
                "^" => {
                    v >= req
                        && if req.major > 0 {
                            v.major == req.major
                        } else if req.minor > 0 {
                            v.major == 0 && v.minor == req.minor
                        } else {
                            v.major == 0 && v.minor == 0 && v.patch == req.patch
                        }
                }
                "~" => v >= req && v.major == req.major && v.minor == req.minor,
                _ => false,
            }
        })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LockedPackage {
    pub name: String,
    pub version: Version,
    pub checksum: String,
}
fn validate_locked_package(package: &LockedPackage) -> R<()> {
    valid_name(&package.name)?;
    if package.checksum.len() != 64
        || !package
            .checksum
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(PackageError(format!(
            "checksum harus SHA-256 hex lowercase untuk {}@{}",
            package.name, package.version
        )));
    }
    Ok(())
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Lockfile {
    pub packages: Vec<LockedPackage>,
}
impl Lockfile {
    pub fn encode(&self) -> String {
        let mut s = String::from("format = \"vie-lock-1\"\n\n");
        let mut p = self.packages.clone();
        p.sort_by(|a, b| a.name.cmp(&b.name));
        for x in p {
            s.push_str("[[package]]\n");
            s.push_str(&format!(
                "name = \"{}\"\nversion = \"{}\"\nchecksum = \"sha256:{}\"\n\n",
                x.name, x.version, x.checksum
            ));
        }
        s
    }
    pub fn parse(s: &str) -> R<Self> {
        let mut packages = Vec::new();
        let (mut n, mut v, mut c) = (None, None, None);
        for line in s.lines() {
            let l = line.trim();
            if l == "[[package]]" {
                flush(&mut packages, &mut n, &mut v, &mut c)?;
                continue;
            }
            if let Some((k, x)) = l.split_once('=') {
                let x = x.trim().trim_matches('"');
                match k.trim() {
                    "format" => {
                        if x != "vie-lock-1" {
                            return Err(PackageError("format lockfile tidak didukung".into()));
                        }
                    }
                    "name" => n = Some(x.to_string()),
                    "version" => v = Some(Version::parse(x)?),
                    "checksum" => c = Some(x.strip_prefix("sha256:").unwrap_or(x).into()),
                    _ => {}
                }
            }
        }
        flush(&mut packages, &mut n, &mut v, &mut c)?;
        for package in &packages {
            validate_locked_package(package)?;
        }
        let lock = Self { packages };
        if lock.encode() != s {
            return Err(PackageError(
                "lockfile tidak kanonik atau tidak valid".into(),
            ));
        }
        Ok(lock)
    }
}
fn flush(
    p: &mut Vec<LockedPackage>,
    n: &mut Option<String>,
    v: &mut Option<Version>,
    c: &mut Option<String>,
) -> R<()> {
    if n.is_none() && v.is_none() && c.is_none() {
        return Ok(());
    }
    p.push(LockedPackage {
        name: n
            .take()
            .ok_or_else(|| PackageError("lock package tanpa name".into()))?,
        version: v
            .take()
            .ok_or_else(|| PackageError("lock package tanpa version".into()))?,
        checksum: c
            .take()
            .ok_or_else(|| PackageError("lock package tanpa checksum".into()))?,
    });
    Ok(())
}
fn pkgdir(reg: &Path, n: &str, v: Version) -> PathBuf {
    reg.join(n).join(v.to_string())
}
pub fn publish(source: &Path, registry: &Path) -> R<LockedPackage> {
    let metadata = Metadata::read(source)?;
    let entry = source.join(&metadata.entry);
    if !entry.is_file() {
        return Err(PackageError(format!(
            "entry package tidak ada: {}",
            entry.display()
        )));
    }
    let destination = pkgdir(registry, &metadata.name, metadata.version);
    let parent = destination
        .parent()
        .ok_or_else(|| PackageError("path registry tidak memiliki parent".into()))?;
    fs::create_dir_all(parent).map_err(err)?;
    ensure_real_directory(parent)?;
    match fs::symlink_metadata(&destination) {
        Ok(_) => {
            return Err(PackageError(
                "package/version sudah terbit; registry immutable".into(),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(err(error)),
    }
    let prefix = format!(".vpm-publish-{}-{}-", metadata.name, metadata.version);
    remove_prefix_entries(parent, &prefix)?;
    let stage = unique_sibling(parent, &prefix);
    let publish_result = (|| {
        copy_tree(source, &stage)?;
        let checksum = tree_hash(&stage)?;
        fs::write(stage.join(".sha256"), format!("{checksum}\n")).map_err(err)?;
        fs::rename(&stage, &destination).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                PackageError("package/version sudah terbit; registry immutable".into())
            } else {
                err(error)
            }
        })?;
        Ok(checksum)
    })();
    if publish_result.is_err() {
        remove_owned_staging(&stage);
    }
    let checksum = publish_result?;
    Ok(LockedPackage {
        name: metadata.name,
        version: metadata.version,
        checksum,
    })
}
fn remove_prefix_entries(parent: &Path, prefix: &str) -> R<()> {
    for entry in fs::read_dir(parent).map_err(err)? {
        let entry = entry.map_err(err)?;
        if entry.file_name().to_string_lossy().starts_with(prefix) {
            remove_owned_staging(&entry.path());
        }
    }
    Ok(())
}
fn copy_tree(src: &Path, dst: &Path) -> R<()> {
    fs::create_dir_all(dst).map_err(err)?;
    for e in fs::read_dir(src).map_err(err)? {
        let e = e.map_err(err)?;
        let ty = e.file_type().map_err(err)?;
        if ty.is_symlink() {
            return Err(PackageError("symlink tidak diizinkan pada package".into()));
        }
        let p = e.path();
        let q = dst.join(e.file_name());
        if ty.is_dir() {
            copy_tree(&p, &q)?
        } else if ty.is_file() {
            fs::copy(&p, &q).map_err(err)?;
        }
    }
    Ok(())
}
fn err(e: std::io::Error) -> PackageError {
    PackageError(e.to_string())
}
fn candidates(reg: &Path, name: &str) -> R<Vec<(Version, PathBuf)>> {
    valid_name(name)?;
    let d = reg.join(name);
    let mut out = Vec::new();
    if !d.exists() {
        return Ok(out);
    }
    for e in fs::read_dir(d).map_err(err)? {
        let e = e.map_err(err)?;
        if !e.file_type().map_err(err)?.is_dir() {
            continue;
        }
        if let Ok(v) = Version::parse(&e.file_name().to_string_lossy()) {
            out.push((v, e.path()))
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.0));
    Ok(out)
}
fn dependency_cycle(
    registry: &Path,
    selected: &BTreeMap<String, LockedPackage>,
) -> R<Option<String>> {
    let mut graph = BTreeMap::<String, Vec<String>>::new();
    for (name, package) in selected {
        let metadata = Metadata::read(&pkgdir(registry, name, package.version))?;
        graph.insert(
            name.clone(),
            metadata
                .dependencies
                .keys()
                .filter(|dep| selected.contains_key(*dep))
                .cloned()
                .collect(),
        );
    }
    fn visit(
        name: &str,
        graph: &BTreeMap<String, Vec<String>>,
        active: &mut BTreeSet<String>,
        done: &mut BTreeSet<String>,
    ) -> bool {
        if done.contains(name) {
            return false;
        }
        if !active.insert(name.to_owned()) {
            return true;
        }
        for dep in graph.get(name).into_iter().flatten() {
            if visit(dep, graph, active, done) {
                return true;
            }
        }
        active.remove(name);
        done.insert(name.to_owned());
        false
    }
    let (mut active, mut done) = (BTreeSet::new(), BTreeSet::new());
    for name in graph.keys() {
        if visit(name, &graph, &mut active, &mut done) {
            return Ok(Some(name.clone()));
        }
    }
    Ok(None)
}
pub fn resolve(dependencies: &BTreeMap<String, String>, registry: &Path) -> R<Lockfile> {
    fn solve(
        registry: &Path,
        requirements: BTreeMap<String, Vec<String>>,
        selected: BTreeMap<String, LockedPackage>,
    ) -> R<BTreeMap<String, LockedPackage>> {
        for (name, package) in &selected {
            for req in requirements.get(name).into_iter().flatten() {
                if !VersionReq::parse(req)?.matches(package.version) {
                    return Err(PackageError(format!(
                        "constraint konflik untuk {name}: {} tidak memenuhi {req}",
                        package.version
                    )));
                }
            }
        }
        let next = requirements
            .keys()
            .find(|n| !selected.contains_key(*n))
            .cloned();
        let Some(name) = next else {
            if let Some(cycle) = dependency_cycle(registry, &selected)? {
                return Err(PackageError(format!("dependency cycle pada {cycle}")));
            }
            return Ok(selected);
        };
        let reqs = requirements.get(&name).cloned().unwrap_or_default();
        let mut last_error = None;
        for (version, dir) in candidates(registry, &name)? {
            let parsed = reqs
                .iter()
                .map(|r| VersionReq::parse(r))
                .collect::<R<Vec<_>>>()?;
            if !parsed.iter().all(|r| r.matches(version)) {
                continue;
            }
            let metadata = Metadata::read(&dir)?;
            let checksum = tree_hash(&dir)?;
            let recorded = fs::read_to_string(dir.join(".sha256"))
                .map_err(|_| PackageError(format!("checksum hilang: {name}@{version}")))?;
            if checksum != recorded.trim() {
                return Err(PackageError(format!("integrity gagal: {name}@{version}")));
            }
            let mut next_requirements = requirements.clone();
            for (dep, req) in &metadata.dependencies {
                next_requirements
                    .entry(dep.clone())
                    .or_default()
                    .push(req.clone());
            }
            let mut next_selected = selected.clone();
            next_selected.insert(
                name.clone(),
                LockedPackage {
                    name: name.clone(),
                    version,
                    checksum,
                },
            );
            match solve(registry, next_requirements, next_selected) {
                Ok(result) => return Ok(result),
                Err(e) => last_error = Some(e),
            }
        }
        Err(last_error.unwrap_or_else(|| {
            PackageError(format!(
                "tidak ada versi terbit yang memenuhi {name} {}",
                reqs.join(", ")
            ))
        }))
    }
    let mut requirements = BTreeMap::new();
    for (name, req) in dependencies {
        requirements.insert(name.clone(), vec![req.clone()]);
    }
    let selected = solve(registry, requirements, BTreeMap::new())?;
    Ok(Lockfile {
        packages: selected.into_values().collect(),
    })
}
pub fn write_lock(path: &Path, lock: &Lockfile) -> R<()> {
    fs::write(path, lock.encode()).map_err(err)
}
pub fn validate_lock(
    lock: &Lockfile,
    registry: &Path,
    dependencies: &BTreeMap<String, String>,
) -> R<()> {
    let mut selected = BTreeMap::new();
    for p in &lock.packages {
        validate_locked_package(p)?;
        if selected.insert(p.name.clone(), p).is_some() {
            return Err(PackageError(format!(
                "package duplikat di lockfile: {}",
                p.name
            )));
        }
        let dir = pkgdir(registry, &p.name, p.version);
        let actual = tree_hash(&dir)?;
        if actual != p.checksum {
            return Err(PackageError(format!(
                "checksum lock tidak cocok {}@{}",
                p.name, p.version
            )));
        }
        let recorded = fs::read_to_string(dir.join(".sha256")).map_err(err)?;
        if recorded.trim() != p.checksum {
            return Err(PackageError(format!(
                "checksum registry tidak cocok {}@{}",
                p.name, p.version
            )));
        }
    }
    let cycle_packages = selected
        .iter()
        .map(|(name, package)| (name.clone(), (*package).clone()))
        .collect();
    if let Some(cycle) = dependency_cycle(registry, &cycle_packages)? {
        return Err(PackageError(format!("dependency cycle pada {cycle}")));
    }
    let mut required = dependencies.clone();
    let mut done = BTreeSet::new();
    while let Some((name, req)) = required.iter().next().map(|(n, r)| (n.clone(), r.clone())) {
        required.remove(&name);
        if !done.insert(name.clone()) {
            continue;
        }
        let p = selected
            .get(&name)
            .ok_or_else(|| PackageError(format!("package wajib hilang dari lockfile: {name}")))?;
        let constraint = VersionReq::parse(&req)?;
        if !constraint.matches(p.version) {
            return Err(PackageError(format!(
                "lock {}@{} tidak memenuhi {req}",
                name, p.version
            )));
        }
        let metadata = Metadata::read(&pkgdir(registry, &name, p.version))?;
        for (child, child_req) in metadata.dependencies {
            if let Some(existing) = required.get(&child) {
                if existing != &child_req {
                    let old = VersionReq::parse(existing)?;
                    let new = VersionReq::parse(&child_req)?;
                    let target = selected
                        .get(&child)
                        .ok_or_else(|| PackageError(format!("dependency hilang: {child}")))?;
                    if !old.matches(target.version) || !new.matches(target.version) {
                        return Err(PackageError(format!(
                            "constraint dependency konflik untuk {child}"
                        )));
                    }
                }
            } else {
                required.insert(child, child_req);
            }
        }
    }
    if done.len() != selected.len() {
        return Err(PackageError(
            "lockfile memuat package yang tidak terjangkau dari manifest".into(),
        ));
    }
    Ok(())
}
pub fn install_locked(lock: &Lockfile, registry: &Path, cache: &Path) -> R<()> {
    let mut seen = BTreeSet::new();
    for package in &lock.packages {
        validate_locked_package(package)?;
        if !seen.insert(package.name.clone()) {
            return Err(PackageError(format!(
                "package duplikat di lockfile: {}",
                package.name
            )));
        }
        let source = pkgdir(registry, &package.name, package.version);
        let actual = tree_hash(&source)?;
        let recorded = fs::read_to_string(source.join(".sha256")).map_err(err)?;
        if actual != package.checksum || recorded.trim() != package.checksum {
            return Err(PackageError(format!(
                "integrity registry gagal {}@{}",
                package.name, package.version
            )));
        }

        fs::create_dir_all(cache).map_err(err)?;
        let package_dir = cache.join(&package.name);
        ensure_real_directory(&package_dir)?;
        fs::create_dir_all(&package_dir).map_err(err)?;
        let prefix = staging_prefix(package);
        recover_interrupted_install(&package_dir, package, &prefix)?;
        let destination = package_dir.join(package.version.to_string());
        match fs::symlink_metadata(&destination) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() || (!metadata.is_dir() && !metadata.is_file())
                {
                    return Err(PackageError(format!(
                        "cache path bukan file/direktori aman: {}",
                        destination.display()
                    )));
                }
                if metadata.is_dir()
                    && tree_hash(&destination).is_ok_and(|hash| hash == package.checksum)
                {
                    continue;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(err(error)),
        }

        let stage = unique_sibling(&package_dir, &prefix);
        let backup_prefix = format!(".vpm-backup-{}-{}-", package.name, package.version);
        let backup = unique_sibling(&package_dir, &backup_prefix);
        let install = (|| {
            copy_tree(&source, &stage)?;
            if tree_hash(&stage)? != package.checksum {
                return Err(PackageError("integrity cache gagal setelah salin".into()));
            }
            let had_destination = match fs::symlink_metadata(&destination) {
                Ok(_) => {
                    fs::rename(&destination, &backup).map_err(err)?;
                    true
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
                Err(error) => return Err(err(error)),
            };
            if let Err(error) = fs::rename(&stage, &destination) {
                if had_destination {
                    let _ = fs::rename(&backup, &destination);
                }
                return Err(err(error));
            }
            if had_destination {
                remove_owned_staging(&backup);
                if fs::symlink_metadata(&backup).is_ok() {
                    return Err(PackageError(format!(
                        "gagal membersihkan cache lama {}@{}",
                        package.name, package.version
                    )));
                }
            }
            Ok(())
        })();
        if install.is_err() {
            remove_owned_staging(&stage);
            if !destination.exists() && backup.exists() {
                let _ = fs::rename(&backup, &destination);
            }
        }
        install?;
    }
    Ok(())
}
fn ensure_real_directory(path: &Path) -> R<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            Err(PackageError(format!(
                "cache parent bukan direktori aman: {}",
                path.display()
            )))
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(err(error)),
    }
}
fn staging_prefix(package: &LockedPackage) -> String {
    format!(".vpm-staging-{}-{}-", package.name, package.version)
}
fn unique_sibling(parent: &Path, prefix: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut candidate = parent.join(format!("{prefix}{}-{nonce}", std::process::id()));
    let mut sequence = 0u64;
    while candidate.exists() {
        sequence += 1;
        candidate = parent.join(format!("{prefix}{}-{nonce}-{sequence}", std::process::id()));
    }
    candidate
}
fn remove_owned_staging(path: &Path) {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || metadata.is_file() => {
            let _ = fs::remove_file(path);
        }
        Ok(metadata) if metadata.is_dir() => {
            let _ = fs::remove_dir_all(path);
        }
        _ => {}
    }
}
fn recover_interrupted_install(parent: &Path, package: &LockedPackage, prefix: &str) -> R<()> {
    let backup_prefix = format!(".vpm-backup-{}-{}-", package.name, package.version);
    let destination = parent.join(package.version.to_string());
    let mut backups = Vec::new();
    for entry in fs::read_dir(parent).map_err(err)? {
        let entry = entry.map_err(err)?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) {
            remove_owned_staging(&entry.path());
        } else if name.starts_with(&backup_prefix) {
            backups.push(entry.path());
        }
    }
    backups.sort();
    if !destination.exists()
        && let Some(backup) = backups.pop()
    {
        fs::rename(backup, &destination).map_err(err)?;
    }
    for backup in backups {
        remove_owned_staging(&backup);
    }
    Ok(())
}
pub fn tree_hash(root: &Path) -> R<String> {
    let mut files = Vec::new();
    gather(root, root, &mut files)?;
    files.sort();
    let mut data = Vec::new();
    for (rel, path) in files {
        let b = fs::read(path).map_err(err)?;
        data.extend_from_slice(&(rel.len() as u64).to_be_bytes());
        data.extend_from_slice(rel.as_bytes());
        data.extend_from_slice(&(b.len() as u64).to_be_bytes());
        data.extend_from_slice(&b)
    }
    Ok(hex(&sha256(&data)))
}
fn gather(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> R<()> {
    for e in fs::read_dir(dir).map_err(err)? {
        let e = e.map_err(err)?;
        let t = e.file_type().map_err(err)?;
        if t.is_symlink() {
            return Err(PackageError("symlink tidak diizinkan".into()));
        }
        if t.is_dir() {
            gather(root, &e.path(), out)?
        } else if t.is_file() {
            let p = e.path();
            let relative = p
                .strip_prefix(root)
                .map_err(|error| PackageError(format!("path di luar root paket: {error}")))?;
            // Only the registry sidecar at the package root is excluded. A nested
            // file named `.sha256` is package content and must participate in the
            // integrity hash just like every other file.
            if relative == Path::new(".sha256") {
                continue;
            }
            out.push((relative.to_string_lossy().replace('\\', "/"), p));
        }
    }
    Ok(())
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
// Small dependency-free SHA-256 implementation.
#[allow(clippy::chunks_exact_to_as_chunks)]
fn sha256(input: &[u8]) -> [u8; 32] {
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
    let mut d = input.to_vec();
    let bits = (d.len() as u64) * 8;
    d.push(128);
    while d.len() % 64 != 56 {
        d.push(0)
    }
    d.extend_from_slice(&bits.to_be_bytes());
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
    for c in d.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, x) in c.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes(x.try_into().unwrap())
        }
        for i in 16..64 {
            let a = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let b = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(a)
                .wrapping_add(w[i - 7])
                .wrapping_add(b)
        }
        let (mut a, mut b, mut cc, mut dd, mut e, mut f, mut g, mut z) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = z
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & cc) ^ (b & cc);
            let t2 = s0.wrapping_add(maj);
            z = g;
            g = f;
            f = e;
            e = dd.wrapping_add(t1);
            dd = cc;
            cc = b;
            b = a;
            a = t1.wrapping_add(t2)
        }
        for (i, x) in [a, b, cc, dd, e, f, g, z].iter().enumerate() {
            h[i] = h[i].wrapping_add(*x)
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes())
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn semver() {
        assert!(
            VersionReq::parse("^1.2.0")
                .unwrap()
                .matches(Version::parse("1.9.9").unwrap())
        );
        assert!(
            !VersionReq::parse("^1.2.0")
                .unwrap()
                .matches(Version::parse("2.0.0").unwrap())
        );
        assert!(Version::parse("01.2.3").is_err());
        assert!(Version::parse("1.02.3").is_err());
        assert!(Version::parse("1.2.03").is_err());
        assert!(Metadata::parse("name = \"outside\"\n").is_err());
        assert!(
            Metadata::parse("[crate]\nname = \"ok\"\nversion = \"1.0.0\"\nunknown = \"x\"\n")
                .is_err()
        );
        for invalid in [
            "^",
            "~",
            ">=",
            "1.2.3,",
            ",1.2.3",
            "1.2.3,,<2.0.0",
            "==1.2.3",
            "^>1.2.3",
        ] {
            assert!(VersionReq::parse(invalid).is_err(), "accepted {invalid}");
        }
        let bounded = VersionReq::parse(">=1.2.0,<2.0.0").unwrap();
        assert!(bounded.matches(Version::parse("1.9.9").unwrap()));
        assert!(!bounded.matches(Version::parse("2.0.0").unwrap()));
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn tree_hash_excludes_only_the_root_integrity_sidecar() {
        let base = std::env::temp_dir().join(format!("vpm-tree-hash-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("src/nested")).unwrap();
        fs::write(base.join("src/lib.un"), "fungsi utama() hasil void {}\n").unwrap();
        fs::write(base.join("src/nested/.sha256"), "nested content v1\n").unwrap();
        fs::write(base.join(".sha256"), "registry sidecar v1\n").unwrap();

        let initial = tree_hash(&base).unwrap();

        // The root sidecar is generated after hashing and must not hash itself.
        fs::write(base.join(".sha256"), "registry sidecar v2\n").unwrap();
        assert_eq!(tree_hash(&base).unwrap(), initial);

        // A nested file with the same basename is ordinary package content.
        fs::write(base.join("src/nested/.sha256"), "nested content v2\n").unwrap();
        assert_ne!(tree_hash(&base).unwrap(), initial);

        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn local_registry_resolves_installs_and_detects_tampering() {
        let base = std::env::temp_dir().join(format!("vpm-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let registry = base.join("registry");
        let cache = base.join("cache");
        let source = base.join("source");
        fs::create_dir_all(source.join("src")).unwrap();
        fs::write(
            source.join("package.vmd"),
            "[crate]\nname = \"sample\"\nversion = \"1.2.0\"\nentry = \"src/lib.un\"\n",
        )
        .unwrap();
        fs::write(
            source.join("src/lib.un"),
            "fungsi value() hasil i32 { kembalikan 42 }\n",
        )
        .unwrap();
        fs::write(source.join("src/.sha256"), "package payload sidecar name\n").unwrap();
        let interrupted_publish = registry
            .join("sample")
            .join(".vpm-publish-sample-1.2.0-interrupted");
        fs::create_dir_all(&interrupted_publish).unwrap();
        fs::write(interrupted_publish.join("partial"), "interrupted publish").unwrap();
        let published = publish(&source, &registry).unwrap();
        assert!(!interrupted_publish.exists());
        assert!(publish(&source, &registry).is_err());
        let deps = BTreeMap::from([("sample".to_owned(), "^1.0.0".to_owned())]);
        let first = resolve(&deps, &registry).unwrap();
        let second = resolve(&deps, &registry).unwrap();
        assert_eq!(first.encode(), second.encode());
        assert_eq!(first.packages[0].checksum, published.checksum);
        validate_lock(&first, &registry, &deps).unwrap();
        install_locked(&first, &registry, &cache).unwrap();
        let cached = cache.join("sample/1.2.0");
        assert_eq!(tree_hash(&cached).unwrap(), published.checksum);
        let package_dir = cache.join("sample");
        let interrupted_stage = package_dir.join(".vpm-staging-sample-1.2.0-interrupted");
        fs::create_dir_all(interrupted_stage.join("src")).unwrap();
        fs::write(interrupted_stage.join("partial"), "interrupted").unwrap();
        fs::write(cached.join("src/lib.un"), "corrupt cache").unwrap();
        install_locked(&first, &registry, &cache).unwrap();
        assert_eq!(tree_hash(&cached).unwrap(), published.checksum);
        assert!(!interrupted_stage.exists());

        // A process may stop just after moving a corrupt destination to backup.
        fs::write(
            cached.join("src/lib.un"),
            "corrupt before interrupted backup",
        )
        .unwrap();
        let backup = package_dir.join(".vpm-backup-sample-1.2.0-interrupted");
        fs::rename(&cached, &backup).unwrap();
        install_locked(&first, &registry, &cache).unwrap();
        assert_eq!(tree_hash(&cached).unwrap(), published.checksum);
        assert!(!backup.exists());

        fs::remove_dir_all(&cached).unwrap();
        fs::write(&cached, "cache path replaced with a regular file").unwrap();
        install_locked(&first, &registry, &cache).unwrap();
        assert_eq!(tree_hash(&cached).unwrap(), published.checksum);

        fs::write(
            registry.join("sample/1.2.0/src/.sha256"),
            "tampered nested sidecar",
        )
        .unwrap();
        assert!(resolve(&deps, &registry).is_err());
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn resolver_backtracks_for_later_compatible_constraints() {
        let base = std::env::temp_dir().join(format!("vpm-backtrack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let registry = base.join("registry");
        fn package(
            registry: &Path,
            base: &Path,
            name: &str,
            version: &str,
            dep: Option<(&str, &str)>,
        ) {
            let root = base.join(format!("{name}-{version}"));
            fs::create_dir_all(root.join("src")).unwrap();
            let mut text = format!("[crate]\nname = \"{name}\"\nversion = \"{version}\"\n");
            if let Some((dn, req)) = dep {
                text.push_str(&format!("\n[dependencies]\n{dn} = \"{req}\"\n"))
            }
            fs::write(root.join("package.vmd"), text).unwrap();
            fs::write(root.join("src/lib.un"), "source\n").unwrap();
            publish(&root, registry).unwrap();
        }
        package(&registry, &base, "zzz", "1.2.0", None);
        package(&registry, &base, "zzz", "1.4.0", None);
        package(&registry, &base, "aaa", "1.0.0", Some(("zzz", "^1.0.0")));
        package(&registry, &base, "zzza", "1.0.0", Some(("zzz", "<1.3.0")));
        let deps = BTreeMap::from([
            ("aaa".to_owned(), "^1.0.0".to_owned()),
            ("zzza".to_owned(), "^1.0.0".to_owned()),
        ]);
        let lock = resolve(&deps, &registry).unwrap();
        let zzz = lock.packages.iter().find(|p| p.name == "zzz").unwrap();
        assert_eq!(zzz.version, Version::parse("1.2.0").unwrap());
        validate_lock(&lock, &registry, &deps).unwrap();
        let _ = fs::remove_dir_all(base);
    }
    #[test]
    fn incompatible_transitive_constraints_report_the_package_and_ranges() {
        let base = std::env::temp_dir().join(format!("vpm-conflict-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let registry = base.join("registry");
        fn publish_dependent(
            base: &Path,
            registry: &Path,
            name: &str,
            dependency: &str,
            range: &str,
        ) {
            let root = base.join(name);
            fs::create_dir_all(root.join("src")).unwrap();
            fs::write(root.join("package.vmd"), format!(
                "[crate]\nname = \"{name}\"\nversion = \"1.0.0\"\n\n[dependencies]\n{dependency} = \"{range}\"\n"
            )).unwrap();
            fs::write(root.join("src/lib.un"), "source\n").unwrap();
            publish(&root, registry).unwrap();
        }
        let base_pkg = base.join("shared");
        fs::create_dir_all(base_pkg.join("src")).unwrap();
        fs::write(
            base_pkg.join("package.vmd"),
            "[crate]\nname = \"shared\"\nversion = \"1.4.0\"\n",
        )
        .unwrap();
        fs::write(base_pkg.join("src/lib.un"), "source\n").unwrap();
        publish(&base_pkg, &registry).unwrap();
        publish_dependent(&base, &registry, "left", "shared", "^1.0.0");
        publish_dependent(&base, &registry, "right", "shared", "^2.0.0");
        let deps = BTreeMap::from([
            ("left".into(), "^1.0.0".into()),
            ("right".into(), "^1.0.0".into()),
        ]);
        let error = resolve(&deps, &registry).unwrap_err().to_string();
        assert!(
            error.contains("shared") && error.contains("^1.0.0") && error.contains("^2.0.0"),
            "conflict must identify package and both incompatible ranges: {error}"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn resolver_backtracks_away_from_a_cyclic_release() {
        let base = std::env::temp_dir().join(format!("vpm-cycle-backtrack-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let registry = base.join("registry");
        fn publish_alpha(base: &Path, registry: &Path, version: &str, self_cycle: bool) {
            let root = base.join(format!("alpha-{version}"));
            fs::create_dir_all(root.join("src")).unwrap();
            let mut manifest = format!("[crate]\nname = \"alpha\"\nversion = \"{version}\"\n");
            if self_cycle {
                manifest.push_str(&format!("\n[dependencies]\nalpha = \"={version}\"\n"));
            }
            fs::write(root.join("package.vmd"), manifest).unwrap();
            fs::write(root.join("src/lib.un"), "source\n").unwrap();
            publish(&root, registry).unwrap();
        }
        publish_alpha(&base, &registry, "2.0.0", true);
        let cyclic_dir = registry.join("alpha/2.0.0");
        let cyclic_lock = Lockfile {
            packages: vec![LockedPackage {
                name: "alpha".into(),
                version: Version::parse("2.0.0").unwrap(),
                checksum: tree_hash(&cyclic_dir).unwrap(),
            }],
        };
        let only_cyclic = BTreeMap::from([("alpha".to_owned(), "^2.0.0".to_owned())]);
        assert!(
            validate_lock(&cyclic_lock, &registry, &only_cyclic)
                .unwrap_err()
                .to_string()
                .contains("dependency cycle")
        );
        publish_alpha(&base, &registry, "1.0.0", false);
        let deps = BTreeMap::from([("alpha".to_owned(), "*".to_owned())]);
        let lock = resolve(&deps, &registry).unwrap();
        assert_eq!(lock.packages[0].version, Version::parse("1.0.0").unwrap());
        validate_lock(&lock, &registry, &deps).unwrap();
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn lock_validation_checks_transitive_dependencies_and_paths() {
        let base = std::env::temp_dir().join(format!("vpm-transitive-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let registry = base.join("registry");
        fn publish_package(
            base: &Path,
            registry: &Path,
            name: &str,
            dependency: Option<(&str, &str)>,
        ) {
            let root = base.join(name);
            fs::create_dir_all(root.join("src")).unwrap();
            let mut manifest = format!("[crate]\nname = \"{name}\"\nversion = \"1.0.0\"\n");
            if let Some((dep, req)) = dependency {
                manifest.push_str(&format!("\n[dependencies]\n{dep} = \"{req}\"\n"));
            }
            fs::write(root.join("package.vmd"), manifest).unwrap();
            fs::write(root.join("src/lib.un"), "source\n").unwrap();
            publish(&root, registry).unwrap();
        }
        publish_package(&base, &registry, "root", Some(("child", "^1.0.0")));
        publish_package(&base, &registry, "child", None);
        let deps = BTreeMap::from([("root".into(), "^1.0.0".into())]);
        let lock = resolve(&deps, &registry).unwrap();
        assert_eq!(lock.packages.len(), 2);
        let mut missing_child = lock.clone();
        missing_child
            .packages
            .retain(|package| package.name != "child");
        assert!(validate_lock(&missing_child, &registry, &deps).is_err());

        let malicious = Lockfile {
            packages: vec![LockedPackage {
                name: "../escaped".into(),
                version: Version::parse("1.0.0").unwrap(),
                checksum: "a".repeat(64),
            }],
        };
        let cache = base.join("cache");
        assert!(Lockfile::parse(&malicious.encode()).is_err());
        assert!(install_locked(&malicious, &registry, &cache).is_err());
        assert!(!base.join("escaped").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn cache_install_refuses_symlinked_package_parent() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("vpm-cache-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let registry = base.join("registry");
        let cache = base.join("cache");
        let source = base.join("source");
        fs::create_dir_all(source.join("src")).unwrap();
        fs::write(
            source.join("package.vmd"),
            "[crate]\nname = \"safe\"\nversion = \"1.0.0\"\n",
        )
        .unwrap();
        fs::write(source.join("src/lib.un"), "source\n").unwrap();
        publish(&source, &registry).unwrap();
        let deps = BTreeMap::from([("safe".into(), "^1.0.0".into())]);
        let lock = resolve(&deps, &registry).unwrap();
        fs::create_dir_all(&cache).unwrap();
        let outside = base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        symlink(&outside, cache.join("safe")).unwrap();
        assert!(install_locked(&lock, &registry, &cache).is_err());
        assert!(!outside.join("1.0.0").exists());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn lock_roundtrip() {
        let l = Lockfile {
            packages: vec![LockedPackage {
                name: "x".into(),
                version: Version::parse("1.0.0").unwrap(),
                checksum: "a".repeat(64),
            }],
        };
        assert_eq!(Lockfile::parse(&l.encode()).unwrap(), l);
    }
}
