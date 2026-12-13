#!/usr/bin/env python3
"""Compare Rust and self-hosted rejection codes for scalar type mismatches."""

import os
from pathlib import Path
import re
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]
RUST_COMPILER = ROOT / "target/debug/vie"
TARGET = "aarch64-unknown-linux-android24"
LAYOUT = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"
CASES = [
    ("type_decl_f64_int.un", "VUE-TYPE-001"),
    ("type_return_f64_int.un", "VUE-TYPE-004"),
    ("type_argument_f64_int.un", "VUE-TYPE-011"),
    ("type_binary_mismatch.un", "VUE-TYPE-013"),
    ("type_if_condition_int.un", "VUE-TYPE-006"),
    ("type_unary_minus_bool.un", "VUE-TYPE-012"),
    ("type_struct_equality.un", "VUE-TYPE-014"),
    ("type_builtin_wrong_arg.un", "VUE-TYPE-011"),
    ("type_builtin_wrong_arity.un", "VUE-TYPE-010"),
    ("type_print_struct.un", "VUE-TYPE-018"),
]
POSITIVES = ["type_valid_f64.un", "type_print_reference.un"]


def invoke(command: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(command, text=True, capture_output=True, check=False)


def diagnostic_code(result: subprocess.CompletedProcess[str]) -> str | None:
    match = re.search(r"\b(VUE-TYPE-\d{3})\b", result.stdout + result.stderr)
    return match.group(1) if match else None


def main() -> int:
    selfhost = os.environ.get("UNICORN_STAGE")
    if not selfhost:
        raise SystemExit("Set UNICORN_STAGE to the Stage 1, 2, or 3 executable")
    if not RUST_COMPILER.is_file():
        raise SystemExit(f"Rust compiler binary is missing: {RUST_COMPILER}")

    with tempfile.TemporaryDirectory(prefix="unicorn-type-diff-") as temp:
        for filename, expected in CASES:
            source = ROOT / "compiler/tests/negative" / filename
            rust = invoke([str(RUST_COMPILER), "build", str(source), "-o", str(Path(temp) / "rust-out")])
            native = invoke(
                [
                    str(Path(selfhost).resolve()), str(source), "--target", TARGET,
                    "--data-layout", LAYOUT, "-o", str(Path(temp) / "selfhost-out"),
                ]
            )
            rust_code = diagnostic_code(rust)
            self_code = diagnostic_code(native)
            if rust.returncode == 0 or native.returncode == 0:
                raise SystemExit(
                    f"{filename}: invalid program accepted (Rust rc={rust.returncode}, "
                    f"self-hosted rc={native.returncode})"
                )
            if rust_code != expected or self_code != expected:
                raise SystemExit(
                    f"{filename}: diagnostic mismatch; expected={expected}, "
                    f"Rust={rust_code}, self-hosted={self_code}\n"
                    f"self-hosted stderr:\n{native.stderr}"
                )
            print(f"PASS {filename}: both reject with {expected}")

        for positive in POSITIVES:
            source = ROOT / "compiler/tests/positive" / positive
            rust_out = Path(temp) / f"rust-{positive}"
            self_out = Path(temp) / f"selfhost-{positive}"
            rust = invoke([str(RUST_COMPILER), "build", str(source), "-o", str(rust_out)])
            native = invoke(
                [
                    str(Path(selfhost).resolve()), str(source), "--target", TARGET,
                    "--data-layout", LAYOUT, "-o", str(self_out),
                ]
            )
            if rust.returncode != 0 or native.returncode != 0:
                raise SystemExit(
                    f"{positive}: valid program rejected (Rust rc={rust.returncode}, "
                    f"self-hosted rc={native.returncode})\n{rust.stderr}\n{native.stderr}"
                )
            rust_run = invoke([str(rust_out)])
            self_run = invoke([str(self_out)])
            if rust_run.returncode != 0 or self_run.returncode != 0 or rust_run.stdout != self_run.stdout:
                raise SystemExit(
                    f"{positive}: native behavior mismatch\n"
                    f"Rust rc={rust_run.returncode}, stdout={rust_run.stdout!r}, stderr={rust_run.stderr!r}\n"
                    f"self-hosted rc={self_run.returncode}, stdout={self_run.stdout!r}, stderr={self_run.stderr!r}"
                )
            print(f"PASS {positive}: both accept and native stdout matches {rust_run.stdout!r}")

    print(f"SELF-HOSTED TYPE DIFFERENTIAL PASSED: {len(CASES)} negative + {len(POSITIVES)} positive cases")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
