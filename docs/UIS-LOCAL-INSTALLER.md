# UIS local installer milestone

UIS is a separate local installer tool. This milestone detects the current host, builds and verifies a content-hashed local distribution manifest (`uis.vmd`), and installs from an already available distribution directory. It has no remote registry, download/mirror selection, signature trust root, GUI, or multilingual catalog.

## Commands

- `uis detect` prints host OS, architecture, derived target, and locale.
- `uis manifest DIST VERSION TARGET` hashes regular files under a distribution directory and writes `uis.vmd`.
- `uis install DIST PREFIX` installs a compatible distribution if the prefix has no UIS install.
- `uis verify PREFIX` checks installed manifest hashes.
- `uis upgrade DIST PREFIX` requires a strictly newer version with the same target.
- `uis repair DIST PREFIX` reinstalls the exact installed version and target from a verified local distribution.
- `uis uninstall PREFIX` removes manifest-owned files and preserves unrelated files.

A distribution manifest is line-oriented and records format version, semantic version, target, and SHA-256 per relative payload path. Installed state is stored at `PREFIX/.uis/installed.vmd`. Paths must be relative, contain only normal path components, and may not traverse symlink parents. Install/upgrade stages payloads under `.uis/txn-*`, writes old/new manifests and backups, and refuses to overwrite unowned files. The `started` journal marker is created after staging; `payload-applied` is written only after all file operations. On the next `install`, `verify`, `upgrade`, `repair`, or `uninstall`, interrupted transactions roll back before `payload-applied`, or finish the manifest commit if the applied payload verifies. An interrupted repair with identical old/new manifests is distinguished by the payload marker. This recovers process interruption; the implementation does not fsync every file/directory and therefore does not promise power-loss durability on every filesystem.

The CLI intentionally has no success path for absent or invalid distributions. Manifests establish integrity against accidental or post-publication modification; they are not signed and do not establish publisher authenticity.

## Platform status

The current environment is Android/Termux on AArch64 (`aarch64-android`); local install lifecycle and host detection tests run on this host. Linux, Windows, macOS, ARMv7, x86, and RISC-V target labels are mapping preparations only and remain planned/untested. No binary compatibility is implied by a target label.

## Manifest signature design (not implemented)

Format 1 manifests provide SHA-256 integrity only. A future signed distribution should use a detached `uis.vmsig` containing a key identifier, signature algorithm identifier, and signature over a domain-separated, canonical byte representation of `uis.vmd` plus its declared payload digests. The installer must resolve the key identifier through a separately trusted keyring and enforce key rotation/revocation policy; a key bundled only inside the downloaded distribution is not a trust anchor. The current CLI has no signature creation, verification, trust store, or remote download path and must reject no unsigned package only because no signed format exists yet.
