from pathlib import Path
import shutil

def replace_once(path, old, new):
    p = Path(path)
    source = p.read_text()
    count = source.count(old)
    if count != 1:
        raise SystemExit(
            f"GAGAL: {path}: pola ditemukan {count} kali, seharusnya 1."
        )
    backup = p.with_name(p.name + ".backup-vexit")
    if not backup.exists():
        shutil.copy2(p, backup)
    p.write_text(source.replace(old, new, 1))
    print(f"OK: {path}")

replace_once(
    "compiler/src/runtime_ir.un",
    '    jika teks_sama(name, "daftar_i32_tambah")',
    '    jika teks_sama(name, "vexit") { kembalikan 4 }\n'
    '    jika teks_sama(name, "daftar_i32_tambah")'
)

replace_once(
    "compiler/src/runtime_ir.un",
    '    cg_emit_line(out, "declare i32 @system(ptr)")',
    '    cg_emit_line(out, "declare i32 @system(ptr)")\n'
    '    cg_emit_line(out, "declare void @exit(i32)")'
)

replace_once(
    "compiler/src/runtime_ir.un",
    '    cg_emit_line(out, "define internal i32 @vie_vexec(ptr %cmd) {")',
    '    cg_emit_line(out, "define internal void @vie_vexit(i32 %code) {")\n'
    '    cg_emit_line(out, "  call void @exit(i32 %code)")\n'
    '    cg_emit_line(out, "  unreachable")\n'
    '    cg_emit_line(out, "}")\n'
    '\n'
    '    cg_emit_line(out, "define internal i32 @vie_vexec(ptr %cmd) {")'
)

p = Path("compiler/src/main.un")
source = p.read_text()
backup = p.with_name(p.name + ".backup-vexit")

if not backup.exists():
    shutil.copy2(p, backup)

count = source.count("pastikan(salah)")
if count != 11:
    raise SystemExit(
        f"GAGAL: ditemukan {count} pemanggilan, seharusnya 11."
    )

p.write_text(source.replace("pastikan(salah)", "vexit(2)"))
print("OK: compiler/src/main.un")
print("Patch vexit selesai.")
