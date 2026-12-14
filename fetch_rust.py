"""Fetches the Rust toolchain itself: the GNU host (its binaries link without
MSVC on this machine) and the gnullvm target's standard library."""
import hashlib
import os
import re
import sys
import urllib.request

ROOT = r"C:\Users\admin\code\pixel-perch-komet"
DL = os.path.join(ROOT, ".toolchain", "downloads")
os.makedirs(DL, exist_ok=True)

text = urllib.request.urlopen("https://static.rust-lang.org/dist/channel-rust-stable.toml", timeout=60).read().decode("utf-8", "replace")
version = re.search(r'^\[pkg\.rust\]\nversion = "(.*?)"', text, re.M).group(1).split(" ")[0]
date = re.search(r"dist/(\d{4}-\d{2}-\d{2})/", text).group(1)
print("rust", version, "of", date, flush=True)


def hash_of(block_path, key="xz_hash"):
    i = text.find(block_path)
    if i < 0:
        return None
    return re.search(key + r' = "(.*?)"', text[i:i + 900])


def fetch(url, name, want):
    dest = os.path.join(DL, name)
    if os.path.exists(dest) and hashlib.sha256(open(dest, "rb").read()).hexdigest() == want:
        print(name, "already here", flush=True)
        return True
    for attempt in range(3):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "pixelperch-setup"})
            with urllib.request.urlopen(req, timeout=120) as r, open(dest + ".part", "wb") as f:
                total, done = int(r.headers.get("Content-Length") or 0), 0
                while True:
                    chunk = r.read(4 << 20)
                    if not chunk:
                        break
                    f.write(chunk)
                    done += len(chunk)
                    if total and done % (50 << 20) < (4 << 20):
                        print(f"  {name}: {done * 100 // total}%", flush=True)
            got = hashlib.sha256(open(dest + ".part", "rb").read()).hexdigest()
            if got != want:
                print(f"{name}: hash {got[:12]} != {want[:12]}", flush=True)
                continue
            os.replace(dest + ".part", dest)
            print(name, os.path.getsize(dest), "bytes", flush=True)
            return True
        except Exception as e:
            print(f"{name} attempt {attempt + 1}: {e}", flush=True)
    return False


host = text[text.find("[pkg.rust.target.x86_64-pc-windows-gnu]"):]
host_url = re.search(r'xz_url = "(.*?)"', host).group(1)
host_hash = re.search(r'xz_hash = "(.*?)"', host).group(1)
std = hash_of("[pkg.rust-std.target.x86_64-pc-windows-gnullvm]")
ok = fetch(host_url, f"rust-host-{version}.tar.xz", host_hash)
ok = fetch(f"https://static.rust-lang.org/dist/{date}/rust-std-{version}-x86_64-pc-windows-gnullvm.tar.xz", f"rust-std-gnullvm-{version}.tar.xz", std.group(1)) and ok
print("DONE" if ok else "FAILED", flush=True)
sys.exit(0 if ok else 1)
