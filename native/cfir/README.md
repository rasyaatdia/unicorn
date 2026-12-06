# Native CFIR Runner v5

A standalone C11 interpreter for the verified `UNICORN26-SEED-CFIR` 1.2.0
artifact format and Host ABI 3.0. It links to the native Host ABI adapter and
does not link to Go. v5 extends the v4 runtime; integer, array, object,
function-frame, capability, and resource-limit behavior remains in place.

## Build

```sh
clang -std=c11 -O2 -Wall -Wextra -Werror -pedantic \
  -D_POSIX_C_SOURCE=200809L \
  -Inative/hostabi -Inative/cfir \
  native/cfir/runner.c native/cfir/json.c native/hostabi/hostabi.c \
  -lm -o dist/vu-cfir-runner
```

## Run

```sh
./dist/vu-cfir-runner program.ucfir
./dist/vu-cfir-runner program.ucfir --cap 45 -- /path/from/program
```

## Implemented subset

- tagged values: empty, signed 64-bit integer, finite binary64 decimal, UTF-8
  text, boolean, object reference, and array reference;
- decimal literals, decimal arithmetic and comparison, integer/decimal
  promotion, shortest round-trip formatting, and `DECLARE_TYPED` for `teks`
  and `desimal`;
- variables, stack operations, integer arithmetic, text concatenation, and
  boolean operations;
- arrays: `MAKE_ARRAY`, `INDEX_GET`, `INDEX_SET`, `array.new`,
  `array.new_decimal`, and `value.length`;
- objects: `OBJECT_BEGIN`, `OBJECT_FIELD`, `OBJECT_END`, `DEFINE_OBJECT`,
  `MEMBER_GET`, `CMP_SIMILAR`, `CMP_NEAR`, and `CMP_EXACT`;
- object/array identity, nested values, and typed value transfer through
  variables and function frames;
- `CALL_NAME`, nested calls and recursion, max 128 frames;
- jump/branch, print, Host ABI v3 calls, and capability enforcement.

## Object and array limits

- max 2,048 arrays and 65,536 total array elements; max 8,192 per array;
- max 2,048 objects, 32 properties per object, builder depth 64;
- max 128 function call frames.

All limits fail closed. Object property assignment is not implemented because
the current seed IR does not emit a property-set opcode. Native object values
are reference-based; structural comparison follows the B25 semantics and does
not recursively deep-compare nested references. Host ABI v3 has no binary64
value payload, so decimal values are passed to host operations as formatted
text. Integer/integer division retains v4's integer result behavior.

The project-level migration context is documented in `docs/MIGRASI-GO.md`.
The Host ABI adapter contract and its limits are documented in
`native/hostabi/README.md`.
