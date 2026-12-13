#!/usr/bin/env python3
"""Native regression for ASCII character literals in the self-hosted compiler."""

import os
from pathlib import Path
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]
TARGET = "aarch64-unknown-linux-android24"
LAYOUT = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"
EXPECTED = "A\n\"\n\n\n'\n\\\né\nλ\n🎉\n".encode()


def run(command: list[str], **kwargs: object) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(command, check=False, **kwargs)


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

    positive = ROOT / "compiler/tests/char_literals/valid.un"
    negative = [
        ROOT / "compiler/tests/char_literals/invalid_multi.un",
        ROOT / "compiler/tests/char_literals/invalid_unicode_multi.un",
        ROOT / "compiler/tests/char_literals/invalid_escape.un",
    ]
    for compiler_path in compiler_paths:
        compiler = Path(compiler_path).resolve()
        if not compiler.is_file() or not os.access(compiler, os.X_OK):
            raise SystemExit(f"compiler is not executable: {compiler}")
        with tempfile.TemporaryDirectory(prefix="unicorn-char-test-") as temp:
            executable = Path(temp) / "chars"
            args = ["--target", TARGET, "--data-layout", LAYOUT, "-o"]
            built = run([str(compiler), str(positive), *args, str(executable)], capture_output=True)
            if built.returncode != 0:
                raise SystemExit(f"{compiler}: valid character fixture rejected\n{built.stderr.decode(errors='replace')}")
            native = run([str(executable)], capture_output=True)
            if native.returncode != 0 or native.stdout != EXPECTED:
                raise SystemExit(
                    f"{compiler}: native character output mismatch: "
                    f"rc={native.returncode}, stdout={native.stdout!r}, expected={EXPECTED!r}"
                )

            for index, source in enumerate(negative):
                rejected = run(
                    [str(compiler), str(source), *args, str(Path(temp) / f"invalid-{index}")],
                    capture_output=True,
                )
                if rejected.returncode == 0:
                    raise SystemExit(f"{compiler}: malformed character literal was accepted: {source.name}")
        print(f"PASS {compiler}: ASCII and 2/3/4-byte Unicode output; malformed literals rejected")

    print(f"SELF-HOSTED CHARACTER TEST PASSED: {len(compiler_paths)} compiler(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
