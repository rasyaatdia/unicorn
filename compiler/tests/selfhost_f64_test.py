#!/usr/bin/env python3
"""Native regression for self-hosted f64 literals, operations, calls, and output."""

import os
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]
TARGET = "aarch64-unknown-linux-android24"
LAYOUT = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"
EXPECTED = b"4.5\n4.25\n1.5\n15\n20\n0.29999999999999999\n-0.5\n3.5\n1\n1\n1\n1\n1\n1\n1\n"


def main() -> int:
    compiler_paths = [
        value
        for value in (
            os.environ.get("UNICORN_STAGE1"),
            os.environ.get("UNICORN_STAGE2"),
            os.environ.get("UNICORN_STAGE3"),
            os.environ.get("UNICORN_STAGE4"),
        )
        if value
    ]
    if not compiler_paths:
        raise SystemExit("Set UNICORN_STAGE1, UNICORN_STAGE2, and/or UNICORN_STAGE3")

    source = ROOT / "compiler/tests/stage2_f64.un"
    invalid = ROOT / "compiler/tests/negative/f64_bad_exponent.un"
    for compiler_path in compiler_paths:
        compiler = Path(compiler_path).resolve()
        if not compiler.is_file() or not os.access(compiler, os.X_OK):
            raise SystemExit(f"compiler is not executable: {compiler}")
        with tempfile.TemporaryDirectory(prefix="unicorn-f64-test-") as temp:
            executable = Path(temp) / "f64"
            built = subprocess.run(
                [
                    str(compiler), str(source), "--target", TARGET, "--data-layout", LAYOUT,
                    "-o", str(executable),
                ],
                capture_output=True,
                check=False,
            )
            if built.returncode != 0:
                raise SystemExit(f"{compiler}: f64 fixture rejected\n{built.stderr.decode(errors='replace')}")
            native = subprocess.run([str(executable)], capture_output=True, check=False)
            if native.returncode != 0 or native.stdout != EXPECTED:
                raise SystemExit(
                    f"{compiler}: native f64 output mismatch: "
                    f"rc={native.returncode}, stdout={native.stdout!r}, expected={EXPECTED!r}"
                )
            rejected = subprocess.run(
                [
                    str(compiler), str(invalid), "--target", TARGET, "--data-layout", LAYOUT,
                    "-o", str(Path(temp) / "invalid"),
                ],
                capture_output=True,
                check=False,
            )
            if rejected.returncode == 0:
                raise SystemExit(f"{compiler}: malformed f64 exponent was accepted")
        print(f"PASS {compiler}: f64 operations, calls, comparison, and native formatting")

    print(f"SELF-HOSTED F64 TEST PASSED: {len(compiler_paths)} compiler(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
