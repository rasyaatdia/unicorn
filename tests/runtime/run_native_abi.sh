#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$root"
cargo build -p vie-runtime --lib
cc -I crates/vie-runtime/include crates/vie-runtime/tests/native_abi.c \
  target/debug/libvie_runtime.a -ldl -lpthread -lm -lrt -lutil \
  -o target/vie-runtime-native-abi
printf 'line\n' | target/vie-runtime-native-abi > target/vie-runtime-stdout \
  2> target/vie-runtime-stderr
test "$(cat target/vie-runtime-stdout)" = out
test "$(cat target/vie-runtime-stderr)" = err
