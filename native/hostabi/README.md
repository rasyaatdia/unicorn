# Native Host Runtime — Host ABI v3 adapter

This directory contains the first standalone native C implementation of the
host-effectful operation subset in Host ABI v3. It does not embed a CFIR-1 VM
and is not yet called by `bibit/ir_vm.un`; the current Stage 0 execution path
still uses the Go B27 adapter.

## Contract

- Host ABI: `3.0`
- Result contract: `HostCallResult-1`
- Canonical operation IDs: the strings passed to `vu_host_call`
- Capability model: the same 7-bit mask as `bibit/ir_host.un`
- Error identities: `HOST_E_OPERATION`, `HOST_E_ARITY`, `HOST_E_STACK`,
  `HOST_E_TYPE`, `HOST_E_CAPABILITY`, `HOST_E_IO`, `HOST_E_VALUE`,
  `HOST_E_INTERNAL`

The current C adapter implements the host-effectful subset:

- `io.print_line`, `io.write`, `io.newline`, `io.read_text`
- `fs.read_text`, `fs.write_text`, `fs.append_text`, `fs.file_size`,
  `fs.remove_file`, `fs.absolute_path`
- `process.arg_count`, `process.arg_at`, `time.unix_seconds`

Pure operations and VM-owned values such as arrays are not implemented by this
Host ABI adapter. Native CFIR Runner v3 handles the supported array opcodes and
the `array.new` / `value.length` pure builtins inside the VM layer instead.

## Limits

- Text values are limited to 65,535 bytes per result.
- The adapter uses POSIX file descriptors and filesystem calls.
- `fs.absolute_path` performs lexical normalization; it does not resolve
  symbolic links.
- `process.arg_count` and `process.arg_at` use the exact `argc`/`argv` supplied
  by the embedding runner.
- The embedding runner is responsible for deriving and enforcing the artifact's
  required capability mask. The adapter independently checks the mask it is
  passed for each call.
- No filesystem sandbox/root confinement is implemented yet.

## Build/test

From the repository root:

```sh
make test-native-hostabi
```

The Makefile compiles `native/tests/test_hostabi.c` with this adapter and
supplies a temporary absolute directory for the path-normalization check.
A direct compiler invocation is also possible:

```sh
cc -std=c11 -O2 -Wall -Wextra -Werror -pedantic \
  -D_POSIX_C_SOURCE=200809L \
  native/tests/test_hostabi.c native/hostabi/hostabi.c -o build/test-hostabi
printf 'native-input-line\n' | VU_TEST_TMPDIR="$(cd "${TMPDIR:-/tmp}" && pwd)" build/test-hostabi
```

On Termux, `cc`/`clang` can build the native adapter for the device
architecture. This native unit test does not claim that the existing CFIR-1
seed VM has switched from its Go adapter to this C implementation.
