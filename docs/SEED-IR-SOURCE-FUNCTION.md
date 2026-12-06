# Bootstrap 23 — Source-Level Function Lowering

Bootstrap 23 connects source-level `fungsi` declarations to the seed pipeline and
Function Runtime introduced in Bootstrap 22.

## Pipeline

The source is analyzed and serialized through the existing B22 writer/reader.
B23 then creates temporary AST views:

- `UTAMA`: excludes function declarations, prototypes, and statements within
  each function's token range.
- `FUNGSI`: selects the statements belonging to one function body and normalizes
  their nesting depth.

Each view compacts its expression graph and argument references before it is
passed through AST verification, B16 lowering, VIR-0 verification, B18 CFG
construction, B19 CFIR-0 construction, and CFIR verification.

The main view starts the B22 CFIR-1 stream. Each function view is appended as a
function body. Local branch targets are relocated to absolute CFIR instruction
indices. The final `HALT` in a function body is converted to `RETURN_VOID`, so a
function that falls through returns the tagged `KOSONG` value. Calls to names in
the function registry are promoted from `CALL_BUILTIN` to `CALL_NAME` before
B22 verifies the combined stream.

The original AST tables are restored after compilation. The maximum stack size
is retained across main and function views.

## Current supported scope

- Source-level, top-level function declarations and prototypes.
- Named parameters and `CALL_NAME` calls, including forward calls.
- Nested calls, recursion, `RETURN`, and implicit `RETURN_VOID`.
- Main and function bodies using the subset of statements and opcodes accepted
  by the Bootstrap 20 VM and Bootstrap 22 Function Runtime, including supported
  arithmetic, assignments, `IF`, and `WHILE`.
- Up to 64 functions per module, 8 parameters per function, and 128 call frames.

## Explicit limitations

B23 does not yet implement source-level lowering for function values or closures,
`CALL_VALUE`, nested function declarations, or the full set of source constructs.
Unsupported builtins and opcodes such as the current range-loop `MAKE_RANGE` /
`ITER_NEXT` path are rejected before execution. Arrays, objects, exception and
selection constructs, and any opcode not accepted by the B20/B22 VM remain outside
this stage unless a source program lowers entirely to supported instructions.

This stage is seed code executed by the existing Go bootstrap runtime. It does
not replace the production Go frontend, does not produce a native executable,
and does not establish self-hosting. Go remains required until the full compiler
can build itself repeatedly and the resulting compilers pass reproducibility and
regression checks.

## Test

Run from the patch root:

```sh
unicorn26 check unicorn26/bibit/ir_source_function.un
unicorn26 run pengujian-unicorn26-bootstrap.23/ir-source-function-tests.un
```


## Bootstrap 24 — Function Semantic Contract

B24 memperkuat `bibit/semantic.un` sebelum Writer menulis AST. Deklarasi `bakal` dan definisi `fungsi` sekarang harus memiliki arity, tipe hasil, dan tipe setiap parameter yang sama; nama parameter boleh berbeda. Pemanggilan fungsi dengan argumen bertipe tidak cocok ditolak sebelum lowering. Fungsi dengan anotasi hasil `teks`/`desimal` wajib mengembalikan nilai, menolak `kembalikan` tanpa ekspresi, dan harus mengembalikan nilai pada setiap jalur yang dianalisis. Analisis jalur mendukung urutan pernyataan, `jika`/`lainnya jika`/`lainnya`, dan `jika` bertingkat. `selama`/`ulang` tidak dianggap menjamin return; `coba`/`pilih` belum menjadi bagian analisis return-path lengkap.

Suite B24 memiliki 22 pemeriksaan termasuk mismatch prototype, mismatch tipe argumen/hasil, void return, fungsi tanpa return, IF/ELSE lengkap, ELSE-IF, IF bertingkat, serta penolakan return yang hanya berada di loop. B16–B24 berjumlah 240/240 lulus pada binary host B24. Ini memperkuat semantic seed, bukan pengganti semantic analyzer produksi Go. Lihat `docs/SEED-IR-FUNCTION-SEMANTIC.md`.
