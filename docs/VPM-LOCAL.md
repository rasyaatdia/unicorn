# VPM local package workflow

VPM is a package manager separate from the Unicorn installer. This implementation uses a filesystem directory as the registry source; it does not provide an HTTP protocol, remote registry, publisher signatures, or credentials.

## Package metadata and identity

Each package has a `package.vmd` manifest. Its identity is the unique pair `(name, version)` within one registry directory. Versions are numeric `major.minor.patch`; leading zeroes, prerelease labels, and build metadata are currently unsupported. Published versions are immutable. The entry source defaults to `src/lib.un` and must be a relative path without parent traversal.

```toml
[crate]
name = "sapaan"
version = "1.2.0"
entry = "src/lib.un"
```

Dependencies can be declared under `[dependencies]` using exact versions, `*`, caret (`^`), tilde (`~`), or comma-separated comparison constraints such as `>=1.2.0,<2.0.0`. Each comparator must contain a complete numeric version. Empty comparators and malformed operators are errors. The resolver merges transitive constraints, searches versions in deterministic descending order, backtracks on incompatibility and cycles, and reports an error if no acyclic solution exists.

## Local workflow

```sh
vpm init ./contoh/sapaan sapaan 1.2.0
vpm publish ./contoh/sapaan ./registry
vpm resolve ./contoh/aplikasi ./registry
vpm verify ./contoh/aplikasi ./registry
vpm install ./contoh/aplikasi ./registry ./contoh/aplikasi/.vie/packages
vie build ./contoh/aplikasi
vie run ./contoh/aplikasi
```

A project declares packages in `project.vie`:

```toml
[dependencies]
sapaan = "^1.0.0"
```

`vpm resolve` writes a canonical `vie.lock` with sorted package names, versions, and SHA-256 tree checksums. `vpm verify` checks the lock against the manifest and registry graph. `vpm install` verifies registry checksums before copying the package into the requested cache. Project builds read packages from `.vie/packages` and verify their contents against the lock before following source imports.

The native build loads each package's entry `.un` through the regular module graph. Package APIs therefore use ordinary public function names and are called as normal Unicorn functions. This package format does not yet version an API compatibility declaration or enforce semantic-version API stability; version ranges select package artifacts only.

## Integrity and recovery

The registry and package cache reject symlinks inside package trees. SHA-256 hashes cover sorted relative file paths and file contents, excluding the registry's root `.sha256` marker. This detects accidental or malicious content changes relative to a trusted local registry and lockfile; it does not prove who published an artifact because manifests are unsigned.

Cache installation stages a verified copy in a sibling directory and renames it into place. On a later install, abandoned staging directories are recovered, interrupted backup moves are restored, and corrupt cached packages are replaced from the verified registry. A symlink at the package cache parent is rejected. The selected cache root itself is an explicit trust boundary and should be controlled by the user or project owner.

## Verification and limitations

Regression tests cover malformed constraints, numeric version ordering, transitive lock membership, lock path traversal rejection, incompatible constraints with resolver backtracking, cycle backtracking, registry tampering, cache corruption repair, interrupted stage/backup recovery, and symlinked cache parents. An executable project under `contoh/vpm/` was published, resolved, installed, built, and run; rebuilding with the resulting lock produced identical native output on the tested Android/AArch64 host.

Registry compatibility currently means the supported numeric SemVer subset and a single selected version per package name. Prereleases, multiple versions of one package in a single graph, registry authentication, signatures, remote mirrors, and cross-host reproducible builds are not implemented.
