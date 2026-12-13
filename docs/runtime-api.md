# Runtime contract (implementation status)

The native runtime exposes a C ABI in `crates/vie-runtime/include/vie_runtime.h`. Byte strings passed into the ABI are UTF-8 and borrowed for the duration of the call. Returned `VieRuntimeString` values own their allocation and must be released exactly once with `vie_runtime_string_free`; copying the struct does not create another owner. A zero-length input may use a null pointer. File paths are UTF-8. Native file writes replace by default and append when `append != 0`.

Statuses distinguish success, end of input, missing path, I/O failure, malformed UTF-8, and invalid arguments. `vie_runtime_read_line` removes LF and CRLF and distinguishes an empty line (`VIE_OK`, length zero) from EOF (`VIE_EOF`). File reads return complete UTF-8 contents. Output functions write exact bytes without adding a newline and flush before returning. Environment lookup returns `VIE_NOT_FOUND` for an absent key. Each returned string buffer has one explicit free operation.

## Source-level I/O contract

These signatures and behaviors are the contract for future public source bindings. They are **not yet callable Unicorn syntax** because generic result/enum support and owned-text drop semantics do not exist.

```text
vin() hasil Hasil<Teks, IoGalat>
vfin(jalur: pinjam Teks) hasil Hasil<Teks, IoGalat>
vfout(jalur: pinjam Teks, isi: pinjam Teks) hasil Hasil<void, IoGalat>
vferr(jalur: pinjam Teks, isi: pinjam Teks) hasil Hasil<void, IoGalat>
```

- `vin` reads one UTF-8 line from standard input, strips LF or CRLF, and returns newly owned `Teks`. An empty line is a successful empty string; EOF is `IoGalat::AkhirMasukan`.
- `vfin` reads a complete UTF-8 file and returns a newly owned `Teks`; it does not retain a file handle. Invalid UTF-8 and file errors return `IoGalat`.
- `vfout` writes exact UTF-8 contents to `jalur`, creating or truncating the file. `vferr` appends exact UTF-8 contents to `jalur`, creating it if needed. Neither adds a newline. Both borrow input text for the call and return `Hasil<void, IoGalat>`.
- `IoGalat` distinguishes `AkhirMasukan`, `TidakDitemukan`, `IzinDitolak`, `DataTidakValid`, and `Gagal`. The runtime must close each file before returning; no file handle escapes into Unicorn.
- Input paths/text are borrowed only during each call. Returned text has one owner and is cleaned up by the language's normal ownership/drop path. No implicit integer/string conversions are permitted.

The contract preserves `vin`, `vfin`, `vfout`, and `vferr` names. `vout` and `verr` remain standard-output/error functions and write exact contents. This contract does not claim source-level integration until the listed types, ownership cleanup, compiler lowering, and native executable tests exist.
