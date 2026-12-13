#!/usr/bin/env python3
"""Differential & native integration test: Rust Perify vs Self-Hosted Perify (Stage 2 & Stage 3)."""
import os
import subprocess
import tempfile

RUST_VIE = os.environ.get("VIE_BIN", "target/debug/vie")
STAGE2 = os.environ.get("UNICORN_STAGE2", "target/unicorn-stage2")
STAGE3 = os.environ.get("UNICORN_STAGE3", "target/unicorn-stage3")
TARGET = "aarch64-unknown-linux-android24"
LAYOUT = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"
SELF_HOSTED_ONLY = {
    "valid_nested_reference_subtree_replacement_releases_old_owner",
    "reject_nested_reference_subtree_replacement_tracks_new_owner",
    "reject_explicit_end_parent_reference_kept_in_struct_field",
    "valid_nested_reference_field_replacement_releases_old_owner",
    "reject_nested_reference_field_replacement_tracks_new_owner",
    "reject_subtree_replacement_preserves_sibling_field_loan",
    "reject_deep_nested_replacement_tracks_new_owner",
    "reject_branch_nested_reference_replacement_keeps_else_owner_live",
    "reject_branch_nested_reference_replacement_tracks_new_owner",
    "reject_loop_nested_reference_replacement_tracks_new_owner",
    "reject_subtree_replacement_preserves_live_field_alias",
    "valid_ended_field_alias_allows_subtree_replacement",
    "valid_branch_replacement_keeps_field_loan_definite",
    "valid_branch_move_struct_reference_keeps_destination",
    "reject_branch_move_struct_reference_keeps_owner_loan",
}

CASES = [
    # (name, expect_accept, expect_code_substr, expected_stdout, source)
    (
        "valid_shared_borrows_and_vakh",
        True,
        "",
        "10\n10\n20\n",
        """
fungsi utama() hasil void {
    ubah x = 10
    buat r1 = vpin(x)
    buat r2 = vpin(x)
    vout(r1)
    vout(r2)
    vakh r1
    vakh r2
    x = 20
    vout(x)
}
""",
    ),
    (
        "valid_exclusive_borrow_write_and_restore",
        True,
        "",
        "42\n",
        """
fungsi utama() hasil void {
    ubah x = 10
    ubah r = vpinm(x)
    r = 42
    vakh r
    vout(x)
}
""",
    ),
    (
        "valid_disjoint_field_borrows",
        True,
        "",
        "1\n99\n",
        """
struktur Pair { a: i32, b: i32 }
fungsi utama() hasil void {
    ubah p = Pair { a: 1, b: 2 }
    buat ra = vpin(p.a)
    ubah rb = vpinm(p.b)
    rb = 99
    vout(ra)
    vout(rb)
    vakh ra
    vakh rb
}
""",
    ),
    (
        "reject_maybe_moved_reinit_teks",
        False,
        "VUE-PERIFY-001",
        "",
        """
fungsi utama() hasil void {
    ubah x = "awal"
    buat cond = benar
    jika cond {
        buat _y = vlih(x)
    }
    x = "baru"
}
""",
    ),
    (
        "valid_loop_break_continue_and_shadowing",
        True,
        "",
        "3\n",
        """
fungsi utama() hasil void {
    ubah i = 0
    selama i < 5 {
        i = i + 1
        jika i == 2 {
            lanjutkan
        }
        jika i == 3 {
            buat i = 99
            hentikan
        }
    }
    vout(i)
}
""",
    ),
    (
        "reject_use_after_move",
        False,
        "VUE-PERIFY-001",
        "",
        """
fungsi utama() hasil void {
    buat x = "halo"
    buat y = vlih(x)
    vout(x)
}
""",
    ),
    (
        "reject_double_move",
        False,
        "VUE-PERIFY-001",
        "",
        """
fungsi utama() hasil void {
    buat x = "halo"
    buat y = vlih(x)
    buat z = vlih(x)
}
""",
    ),
    (
        "reject_maybe_moved_after_branch",
        False,
        "VUE-PERIFY-001",
        "",
        """
fungsi utama() hasil void {
    buat x = "halo"
    buat c = benar
    jika c {
        buat _y = vlih(x)
    }
    vout(x)
}
""",
    ),
    (
        "reject_shared_exclusive_conflict",
        False,
        "VUE-LOAN-010|VUE-LOAN-017",
        "",
        """
fungsi utama() hasil void {
    ubah x = 10
    buat r1 = vpin(x)
    buat r2 = vpinm(x)
    vout(r1)
    vout(r2)
}
""",
    ),
    (
        "reject_overlapping_field_conflict",
        False,
        "VUE-LOAN-010",
        "",
        """
struktur Pair { a: i32, b: i32 }
fungsi utama() hasil void {
    ubah p = Pair { a: 1, b: 2 }
    buat r1 = vpin(p.a)
    buat r2 = vpinm(p.a)
    vout(r1)
    vout(r2)
}
""",
    ),
    (
        "reject_write_through_shared_ref",
        False,
        "VUE-LOAN-013|VUE-TYPE-002",
        "",
        """
fungsi utama() hasil void {
    ubah x = 10
    buat r = vpin(x)
    r = 20
}
""",
    ),
    (
        "reject_owner_write_during_active_loan",
        False,
        "VUE-LOAN-015",
        "",
        """
fungsi utama() hasil void {
    ubah x = 10
    buat r = vpin(x)
    x = 20
    vout(r)
}
""",
    ),
    (
        "reject_use_borrower_after_vakh",
        False,
        "VUE-LOAN-012",
        "",
        """
fungsi utama() hasil void {
    ubah x = 10
    buat r = vpin(x)
    vakh r
    vout(r)
}
""",
    ),
    (
        "reject_exclusive_reborrow_from_shared",
        False,
        "VUE-LOAN-010|VUE-LOAN-017",
        "",
        """
fungsi utama() hasil void {
    ubah x = 10
    buat r1 = vpin(x)
    buat r2 = vpinm(r1)
    vout(r2)
}
""",
    ),
    (
        "reject_dangling_return_ref",
        False,
        "VUE-TYPE-002|VUE-REF-018",
        "",
        """
fungsi buat_dangling() hasil rujukan<i32> {
    buat lokal = 5
    kembalikan vpin(lokal)
}
fungsi utama() hasil void {
    buat _r = buat_dangling()
}
""",
    ),
    (
        "valid_struct_ref_field_read_and_write",
        True,
        "",
        "55\n",
        """
struktur Holder { r: rujukan_eksklusif<i32> }
fungsi utama() hasil void {
    ubah x = 10
    jika benar {
        ubah h: Holder = Holder { r: vpinm(x) }
        h.r = 55
    }
    vout(x)
}
""",
    ),
    (
        "reject_struct_ref_field_owner_write",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Holder { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    buat s: Holder = Holder { r: vpin(x) }
    x = 2
}
""",
    ),
    (
        "reject_struct_shared_ref_field_write",
        False,
        "VUE-LOAN-013|VUE-REF-011",
        "",
        """
struktur Holder { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    ubah s: Holder = Holder { r: vpin(x) }
    s.r = 4
}
""",
    ),
    (
        "reject_struct_conflicting_multi_ref_fields",
        False,
        "VUE-LOAN-010",
        "",
        """
struktur PairRef { a: rujukan_eksklusif<i32>, b: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    buat s: PairRef = PairRef { a: vpinm(x), b: vpin(x) }
}
""",
    ),
    (
        "reject_nested_struct_ref_escape",
        False,
        "VUE-",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi buat_o() hasil Outer {
    ubah x = 1
    kembalikan Outer { inner: Inner { r: vpin(x) } }
}
fungsi utama() hasil void {}
""",
    ),
    (
        "reject_suspended_parent_use",
        False,
        "VUE-LOAN-020",
        "",
        """
fungsi utama() hasil void {
    ubah x = 1
    ubah p = vpinm(x)
    buat c = vpin(p)
    p = 2
    vout(c)
}
""",
    ),
    (
        "reject_vakh_parent_while_child_active",
        False,
        "VUE-LOAN-019",
        "",
        """
fungsi utama() hasil void {
    ubah x = 1
    ubah p = vpinm(x)
    buat c = vpin(p)
    vakh p
    vout(c)
}
""",
    ),
    (
        "valid_multi_param_select_second_origin",
        True,
        "",
        "22\n11\n22\n",
        """
fungsi pilih(a: rujukan<i32>, b: rujukan<i32>) hasil rujukan_dari<b, i32> {
    kembalikan b
}
fungsi utama() hasil void {
    ubah x = 11
    ubah y = 22
    jika benar {
        buat rx: rujukan<i32> = vpin(x)
        buat ry: rujukan<i32> = vpin(y)
        buat ret_ref = pilih(rx, ry)
        vout(*ret_ref)
    }
    vout(x)
    vout(y)
}
""",
    ),
    (
        "valid_multi_param_nested_call_origin",
        True,
        "",
        "2\n2\n",
        """
fungsi teruskan(a: rujukan<i32>, b: rujukan<i32>) hasil rujukan_dari<a, i32> {
    kembalikan a
}
fungsi bungkus(p: rujukan<i32>, q: rujukan<i32>) hasil rujukan_dari<q, i32> {
    kembalikan q
}
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    jika benar {
        buat rx: rujukan<i32> = vpin(x)
        buat ry: rujukan<i32> = vpin(y)
        buat tmp = bungkus(rx, ry)
        buat res = teruskan(tmp, rx)
        vout(*res)
    }
    vout(y)
}
""",
    ),
    (
        "reject_multi_param_branch_origin_mismatch",
        False,
        "VUE-REF-",
        "",
        """
fungsi pilih(flag: bool, a: rujukan<i32>, b: rujukan<i32>) hasil rujukan_dari<a, i32> {
    jika flag {
        kembalikan a
    } jika tidak {
        kembalikan b
    }
}
fungsi utama() hasil void {}
""",
    ),
    (
        "reject_multi_param_ambiguous_no_dari",
        False,
        "VUE-",
        "",
        """
fungsi pilih(a: rujukan<i32>, b: rujukan<i32>) hasil rujukan<i32> {
    kembalikan a
}
fungsi utama() hasil void {}
""",
    ),
    (
        "valid_unconditional_struct_ref_reassignment",
        True,
        "",
        "3\n",
        """
struktur S { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: S = S { r: vpin(x) }
    s = S { r: vpin(y) }
    x = 3
    vout(x)
}
""",
    ),
    (
        "valid_nested_reference_subtree_replacement_releases_old_owner",
        True,
        "",
        "3\n",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    s.inner = Inner { r: vpin(y) }
    x = 3
    vout(x)
}
""",
    ),
    (
        "valid_nested_reference_field_replacement_releases_old_owner",
        True,
        "",
        "3\n",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    s.inner.r = vpin(y)
    x = 3
    vout(x)
}
""",
    ),
    (
        "reject_nested_reference_field_replacement_tracks_new_owner",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    s.inner.r = vpin(y)
    y = 3
}
""",
    ),
    (
        "reject_subtree_replacement_preserves_sibling_field_loan",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Ref { r: rujukan<i32> }
struktur Inner { left: Ref, right: Ref }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah z = 3
    ubah s: Outer = Outer { inner: Inner { left: Ref { r: vpin(x) }, right: Ref { r: vpin(y) } } }
    s.inner.left = Ref { r: vpin(z) }
    y = 4
}
""",
    ),
    (
        "reject_deep_nested_replacement_tracks_new_owner",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Leaf { r: rujukan<i32> }
struktur Middle { leaf: Leaf }
struktur Outer { middle: Middle }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { middle: Middle { leaf: Leaf { r: vpin(x) } } }
    s.middle.leaf = Leaf { r: vpin(y) }
    y = 3
}
""",
    ),
    (
        "reject_explicit_end_parent_reference_kept_in_struct_field",
        False,
        "VUE-LOAN-019",
        "",
        """
struktur Holder { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    buat r: rujukan<i32> = vpin(x)
    buat h: Holder = Holder { r: r }
    vakh r
    x = 2
}
""",
    ),
    (
        "reject_nested_reference_subtree_replacement_tracks_new_owner",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    s.inner = Inner { r: vpin(y) }
    y = 3
}
""",
    ),
    (
        "reject_branch_nested_reference_replacement_keeps_else_owner_live",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    jika benar {
        s.inner = Inner { r: vpin(y) }
    } jika tidak {}
    x = 3
}
""",
    ),
    (
        "reject_branch_nested_reference_replacement_tracks_new_owner",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    jika benar {
        s.inner = Inner { r: vpin(y) }
    } jika tidak {}
    y = 3
}
""",
    ),
    (
        "reject_loop_nested_reference_replacement_tracks_new_owner",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    ubah run = benar
    selama run {
        s.inner = Inner { r: vpin(y) }
        run = salah
    }
    y = 3
}
""",
    ),
    (
        "valid_ended_field_alias_allows_subtree_replacement",
        True,
        "",
        "3\n2\n",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi teruskan(r: rujukan<i32>) hasil rujukan_dari<r, i32> {
    kembalikan r
}
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    buat alias: rujukan<i32> = teruskan(s.inner.r)
    vakh alias
    s.inner = Inner { r: vpin(y) }
    x = 3
    vout(x)
    vout(*s.inner.r)
}
""",
    ),
    (
        "reject_subtree_replacement_preserves_live_field_alias",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan<i32> }
struktur Outer { inner: Inner }
fungsi teruskan(r: rujukan<i32>) hasil rujukan_dari<r, i32> {
    kembalikan r
}
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpin(x) } }
    buat alias: rujukan<i32> = teruskan(s.inner.r)
    s.inner = Inner { r: vpin(y) }
    x = 3
    vout(alias)
}
""",
    ),
    (
        "valid_branch_replacement_keeps_field_loan_definite",
        True,
        "",
        "7\n",
        """
struktur Inner { r: rujukan_eksklusif<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpinm(x) } }
    jika benar {
        s.inner = Inner { r: vpinm(y) }
    } jika tidak {}
    s.inner.r = 7
    vout(*s.inner.r)
}
""",
    ),
    (
        "valid_branch_move_struct_reference_keeps_destination",
        True,
        "",
        "7\n",
        """
struktur Inner { r: rujukan_eksklusif<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpinm(x) } }
    jika benar {
        buat incoming: Inner = Inner { r: vpinm(y) }
        s.inner = vlih(incoming)
    } jika tidak {}
    s.inner.r = 7
    vout(*s.inner.r)
}
""",
    ),
    (
        "reject_branch_move_struct_reference_keeps_owner_loan",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur Inner { r: rujukan_eksklusif<i32> }
struktur Outer { inner: Inner }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: Outer = Outer { inner: Inner { r: vpinm(x) } }
    jika benar {
        buat incoming: Inner = Inner { r: vpinm(y) }
        s.inner = vlih(incoming)
    } jika tidak {}
    y = 3
}
""",
    ),
    (
        "reject_conditional_branch_old_owner_locked",
        False,
        "VUE-LOAN-015",
        "",
        """
struktur S { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    ubah y = 2
    ubah s: S = S { r: vpin(x) }
    jika benar {
        s = S { r: vpin(y) }
    } jika tidak {}
    x = 3
}
""",
    ),
    (
        "reject_dangling_branch_struct_reassignment",
        False,
        "VUE-REF-025",
        "",
        """
struktur S { r: rujukan<i32> }
fungsi utama() hasil void {
    ubah x = 1
    ubah s: S = S { r: vpin(x) }
    jika benar {
        ubah y = 2
        s = S { r: vpin(y) }
    } jika tidak {}
}
""",
    ),
    (
        "reject_mixed_branch_struct_return",
        False,
        "VUE-REF-025",
        "",
        """
struktur S { r: rujukan<i32> }
fungsi f(p: S, c: bool) hasil S {
    ubah x = 1
    ubah s: S = S { r: vpin(x) }
    jika c {
        s = p
    } jika tidak {}
    kembalikan s
}
fungsi utama() hasil void {}
""",
    ),
]


def run_cmd(cmd):
    return subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)


def main():
    failures = 0
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        for name, expect_accept, expect_code, expect_stdout, src in CASES:
            src_path = os.path.join(tmp, f"{name}.un")
            with open(src_path, "w") as f:
                f.write(src.strip() + "\n")

            # Rust oracle
            rust_out = os.path.join(tmp, f"{name}_rust")
            r_res = run_cmd([RUST_VIE, "build", src_path, "-o", rust_out])
            r_ok = r_res.returncode == 0

            # Stage 2 & Stage 3
            s2_out = os.path.join(tmp, f"{name}_s2")
            s2_res = run_cmd([STAGE2, src_path, "--target", TARGET, "--data-layout", LAYOUT, "-o", s2_out])
            s2_ok = s2_res.returncode == 0

            s3_out = os.path.join(tmp, f"{name}_s3")
            s3_res = run_cmd([STAGE3, src_path, "--target", TARGET, "--data-layout", LAYOUT, "-o", s3_out])
            s3_ok = s3_res.returncode == 0

            rust_compared = name not in SELF_HOSTED_ONLY
            rust_mismatch = rust_compared and r_ok != expect_accept
            if rust_mismatch or s2_ok != expect_accept or s3_ok != expect_accept:
                print(f"[FAIL] {name}: expect={expect_accept} rust={r_ok} s2={s2_ok} s3={s3_ok}")
                print("  rust stderr:", r_res.stderr.strip())
                print("  s2 stderr:", s2_res.stderr.strip())
                failures += 1
                continue

            if not expect_accept:
                expected_codes = expect_code.split("|") if expect_code else []
                if expected_codes and (not any(code in s2_res.stderr for code in expected_codes) or not any(code in s3_res.stderr for code in expected_codes)):
                    print(f"[FAIL] {name}: missing expected code {expect_code} in s2/s3 stderr")
                    print("  s2 stderr:", s2_res.stderr.strip())
                    failures += 1
                    continue
                if rust_compared and expected_codes and not any(code in r_res.stderr for code in expected_codes):
                    print(f"[FAIL] {name}: Rust Perify missing expected code {expect_code}")
                    print("  rust stderr:", r_res.stderr.strip())
                    failures += 1
                    continue
            else:
                # Run all accepted builds so the parity check includes behavior as well as acceptance.
                s2_run = run_cmd([s2_out])
                s3_run = run_cmd([s3_out])
                if s2_run.returncode != 0 or s3_run.returncode != 0:
                    print(f"[FAIL] {name}: native run failed")
                    failures += 1
                    continue
                if s2_run.stdout != expect_stdout or s3_run.stdout != expect_stdout:
                    print(f"[FAIL] {name}: stdout mismatch: got {s2_run.stdout!r}, want {expect_stdout!r}")
                    failures += 1
                    continue
                if rust_compared:
                    rust_run = run_cmd([rust_out])
                    if rust_run.returncode != 0 or rust_run.stdout != expect_stdout:
                        print(f"[FAIL] {name}: Rust native result mismatch: rc={rust_run.returncode}, stdout={rust_run.stdout!r}")
                        failures += 1
                        continue

            print(f"[PASS] {name} (Rust {'compared' if rust_compared else 'unsupported'}, expect_accept={expect_accept})")

    if failures > 0:
        raise SystemExit(f"{failures} differential test(s) failed")
    print(f"ALL {len(CASES)} SELF-HOSTED & NATIVE CASES PASSED; {len(CASES) - len(SELF_HOSTED_ONLY)} also matched Rust Perify parity, {len(SELF_HOSTED_ONLY)} are unsupported by the Rust AST oracle.")


if __name__ == "__main__":
    main()
