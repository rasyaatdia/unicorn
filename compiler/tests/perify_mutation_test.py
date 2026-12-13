#!/usr/bin/env python3
"""Mutation testing untuk Perify self-hosted (compiler/src/perify_solver.un).
Memastikan pemeriksaan penting tidak dapat dilewati tanpa terdeteksi oleh test suite.
"""
import os
import shutil
import subprocess
import tempfile

STAGE2 = os.environ.get("UNICORN_STAGE2", "target/unicorn-stage2")
TARGET = "aarch64-unknown-linux-android24"
LAYOUT = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i8:8:32-i16:16:32-i64:64-i128:128-n32:64-S128-Fn32"

MUTATIONS = [
    (
        "disable_use_after_move_VUE_PERIFY_001",
        'pf_err_at(cfg.file_path, line, "VUE-PERIFY-001", teks_gabung("penggunaan nilai setelah dipindahkan (move): "',
        '// MUTATED: disabled VUE-PERIFY-001 // pf_err_at(cfg.file_path, line, "VUE-PERIFY-001", teks_gabung("penggunaan nilai setelah dipindahkan (move): "',
        "reject_use_after_move",
        """
fungsi utama() hasil void {
    buat x = "halo"
    buat y = vlih(x)
    vout(x)
}
""",
    ),
    (
        "disable_loan_conflict_VUE_LOAN_010",
        'pf_err_at(cfg.file_path, line, "VUE-LOAN-010", "peminjaman konflik dengan peminjaman aktif yang bertabrakan", cfg.err_box)',
        '// MUTATED: disabled VUE-LOAN-010',
        "reject_shared_exclusive_conflict",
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
        "disable_write_shared_VUE_LOAN_013",
        'pf_err_at(cfg.file_path, line, "VUE-LOAN-013", "write melalui shared loan ditolak", cfg.err_box)',
        '// MUTATED: disabled VUE-LOAN-013',
        "reject_write_through_shared_ref",
        """
fungsi utama() hasil void {
    ubah x = 10
    ubah r = vpin(x)
    r = 20
}
""",
    ),
    (
        "disable_owner_conflict_VUE_LOAN_015",
        'pf_err_at(cfg.file_path, line, "VUE-LOAN-015", teks_gabung("akses owner konflik dengan loan aktif pada ", daftar_teks_ambil(cfg.bind_names, bind)), cfg.err_box)',
        '// MUTATED: disabled VUE-LOAN-015',
        "reject_owner_write_during_active_loan",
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
        "disable_use_after_vakh_VUE_LOAN_012",
        'pf_err_at(cfg.file_path, line, "VUE-LOAN-012", "penggunaan borrower setelah loan berakhir atau tidak aktif", cfg.err_box)',
        '// MUTATED: disabled VUE-LOAN-012',
        "reject_use_borrower_after_vakh",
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
        "disable_dangling_ref_VUE_TYPE_002",
        'pf_err_at(cfg.file_path, line, "VUE-TYPE-002", "dangling reference: tidak boleh mengembalikan rujukan ke variabel lokal", cfg.err_box)',
        '// MUTATED: disabled VUE-TYPE-002',
        "reject_dangling_return_ref",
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
        "disable_multi_param_origin_mismatch_VUE_REF_011",
        'pf_err_at(cfg.file_path, line, "VUE-REF-011", "origin rujukan yang dikembalikan tidak cocok dengan parameter yang dideklarasikan", cfg.err_box)',
        '// MUTATED: disabled VUE-REF-011',
        "reject_multi_param_branch_origin_mismatch",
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
        "disable_mixed_branch_struct_return_VUE_REF_025",
        'pf_err_at(cfg.file_path, line, "VUE-REF-025", "tidak boleh mengembalikan struct yang mungkin memegang referensi ke variabel lokal", cfg.err_box)',
        '// MUTATED: disabled VUE-REF-025-struct-ret',
        "reject_mixed_branch_struct_return",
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
    (
        "disable_shorter_scope_struct_reassignment_VUE_REF_025",
        'pf_err_at(cfg.file_path, line, "VUE-REF-025", "referensi struct meminjam variabel dengan scope lebih pendek dari holder", cfg.err_box)',
        '// MUTATED: disabled VUE-REF-025-scope',
        "reject_dangling_branch_struct_reassignment",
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
]


def main():
    killed = 0
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        with open("compiler/src/perify_solver.un") as f:
            orig_solver = f.read()
        with open("compiler/src/perify_cfg.un") as f:
            orig_cfg = f.read()

        for mut_name, target_str, repl_str, case_name, test_src in MUTATIONS:
            mut_dir = os.path.join(tmp, mut_name)
            shutil.copytree("compiler/src", mut_dir)
            if target_str in orig_solver:
                mut_file = os.path.join(mut_dir, "perify_solver.un")
                orig_text = orig_solver
            elif target_str in orig_cfg:
                mut_file = os.path.join(mut_dir, "perify_cfg.un")
                orig_text = orig_cfg
            else:
                raise AssertionError(f"Target string not found for {mut_name}")

            with open(mut_file, "w") as f:
                f.write(orig_text.replace(target_str, repl_str, 1))

            mut_bin = os.path.join(tmp, f"{mut_name}_compiler")
            c_res = subprocess.run(
                [STAGE2, os.path.join(mut_dir, "main.un"), "--target", TARGET, "--data-layout", LAYOUT, "-o", mut_bin],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            assert c_res.returncode == 0, f"Mutant {mut_name} failed to compile: {c_res.stderr}"

            test_path = os.path.join(tmp, f"{case_name}.un")
            with open(test_path, "w") as f:
                f.write(test_src.strip() + "\n")
            test_out = os.path.join(tmp, f"{mut_name}_out")
            t_res = subprocess.run(
                [mut_bin, test_path, "--target", TARGET, "--data-layout", LAYOUT, "-o", test_out],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            if t_res.returncode == 0:
                print(f"[KILLED] {mut_name} -> mutant mistakenly ACCEPTED {case_name}")
                killed += 1
            else:
                raise AssertionError(
                    f"Mutant {mut_name} SURVIVED! It still rejected {case_name}: {t_res.stderr}"
                )

    print(f"MUTATION TESTING PASSED: {killed}/{len(MUTATIONS)} MUTANTS KILLED!")


if __name__ == "__main__":
    main()
