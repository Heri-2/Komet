"""Downloads what the toolchain needs, with Python's own TLS (schannel is
blocked here). Everything lands inside the workspace, in .toolchain."""
import os
import sys
import urllib.request

ROOT = r"C:\Users\admin\code\pixel-perch-komet"
DL = os.path.join(ROOT, ".toolchain", "downloads")
os.makedirs(DL, exist_ok=True)

FILES = [
    ("https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-gnu/rustup-init.exe", "rustup-init.exe"),
    (
        "https://github.com/mstorsjo/llvm-mingw/releases/download/20261202/llvm-mingw-20261202-ucrt-x86_64.zip",
        "llvm-mingw.zip",
    ),
]


def fetch(url, name):
    dest = os.path.join(DL, name)
    for attempt in range(3):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "pixelperch-setup"})
            with urllib.request.urlopen(req, timeout=60) as r, open(dest + ".part", "wb") as f:
                total = int(r.headers.get("Content-Length") or 0)
                done = 0
                while True:
                    chunk = r.read(1 << 20)
                    if not chunk:
                        break
                    f.write(chunk)
                    done += len(chunk)
                    if total and done % (20 << 20) < (1 << 20):
                        print(f"  {name}: {done * 100 // total}%", flush=True)
            os.replace(dest + ".part", dest)
            print(f"{name}: {os.path.getsize(dest)} bytes", flush=True)
            return True
        except Exception as e:
            print(f"{name} attempt {attempt + 1} failed: {e}", flush=True)
    return False


ok = all(fetch(url, name) for url, name in FILES)
print("DONE" if ok else "FAILED", flush=True)
sys.exit(0 if ok else 1)
