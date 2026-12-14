"""Unpacks what was downloaded into .toolchain: llvm-mingw, the GNU host
toolchain, and the gnullvm standard library into the same prefix."""
import glob
import os
import shutil
import sys
import tarfile
import zipfile

ROOT = r"C:\Users\admin\code\pixel-perch-komet"
TC = os.path.join(ROOT, ".toolchain")
DL = os.path.join(TC, "downloads")
PREFIX = os.path.join(TC, "rust")
STAGE = os.path.join(TC, "rust-stage")


def copy_tree(src, dst):
    for base, _dirs, files in os.walk(src):
        rel = os.path.relpath(base, src)
        target = dst if rel == "." else os.path.join(dst, rel)
        os.makedirs(target, exist_ok=True)
        for name in files:
            shutil.copy2(os.path.join(base, name), os.path.join(target, name))


def llvm_mingw():
    existing = glob.glob(os.path.join(TC, "llvm-mingw*"))
    if existing and os.path.isdir(os.path.join(existing[0], "bin")):
        print("llvm-mingw already unpacked:", existing[0], flush=True)
        return True
    zpath = os.path.join(DL, "llvm-mingw.zip")
    print("unpacking llvm-mingw...", flush=True)
    with zipfile.ZipFile(zpath) as z:
        z.extractall(TC)
    print("llvm-mingw:", glob.glob(os.path.join(TC, "llvm-mingw*")), flush=True)
    return True


def host_toolchain():
    if os.path.isfile(os.path.join(PREFIX, "bin", "rustc.exe")):
        print("rust already unpacked:", PREFIX, flush=True)
        return True
    archive = glob.glob(os.path.join(DL, "rust-host-*.tar.xz"))[0]
    print("unpacking", os.path.basename(archive), flush=True)
    shutil.rmtree(STAGE, ignore_errors=True)
    os.makedirs(STAGE, exist_ok=True)
    with tarfile.open(archive, "r:xz") as tar:
        try:
            tar.extractall(STAGE, filter="data")
        except TypeError:
            tar.extractall(STAGE)
    # rust-<version>-<host>/ holds one folder per component; they share bin/
    # and lib/, as `install.sh` would lay them out.
    inner = [os.path.join(STAGE, d) for d in os.listdir(STAGE) if os.path.isdir(os.path.join(STAGE, d))][0]
    for component in ("rustc", "cargo", "rust-mingw", "rust-std-x86_64-pc-windows-gnu"):
        path = os.path.join(inner, component)
        if os.path.isdir(path):
            print("  +", component, flush=True)
            copy_tree(path, PREFIX)
        else:
            print("  ? no", component, flush=True)
    return True


def gnullvm_std():
    target = os.path.join(PREFIX, "lib", "rustlib", "x86_64-pc-windows-gnullvm")
    if os.path.isdir(os.path.join(target, "lib")):
        print("gnullvm std already here", flush=True)
        return True
    archive = glob.glob(os.path.join(DL, "rust-std-gnullvm-*.tar.xz"))[0]
    print("unpacking", os.path.basename(archive), flush=True)
    shutil.rmtree(STAGE + "-std", ignore_errors=True)
    os.makedirs(STAGE + "-std", exist_ok=True)
    with tarfile.open(archive, "r:xz") as tar:
        try:
            tar.extractall(STAGE + "-std", filter="data")
        except TypeError:
            tar.extractall(STAGE + "-std")
    found = []
    for base, dirs, _files in os.walk(STAGE + "-std"):
        if base.replace("\\", "/").endswith("lib/rustlib/x86_64-pc-windows-gnullvm") and "lib" in dirs:
            found.append(base)
    if not found:
        print("  ? no gnullvm std in the archive", flush=True)
        return False
    copy_tree(found[0], target)
    print("  gnullvm std:", target, flush=True)
    return True


ok = llvm_mingw() and host_toolchain() and gnullvm_std()
print("DONE" if ok else "FAILED", flush=True)
sys.exit(0 if ok else 1)
