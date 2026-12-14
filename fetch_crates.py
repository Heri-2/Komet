"""Fetches every crate the two projects lock, into a cargo vendor directory.

Cargo on this machine cannot use HTTPS (schannel has no credentials), but
Python's OpenSSL can. The vendor directory plus a `directory` source in
.cargo/config.toml lets cargo build without the network at all.
"""
import hashlib
import io
import os
import sys
import tarfile
import urllib.request

ROOT = r"C:\Users\admin\code\pixel-perch-komet"
STORE = os.path.join(ROOT, ".toolchain", "crates")
VENDOR = os.path.join(ROOT, "vendor")
os.makedirs(STORE, exist_ok=True)
os.makedirs(VENDOR, exist_ok=True)


def locked(path):
    """(name, version, checksum) for every registry package in a Cargo.lock."""
    out = []
    name = version = checksum = None
    source = ""
    def quoted(line):
        # The lock's own `version = 4` has no quotes; the packages' have.
        parts = line.split('"')
        return parts[1] if len(parts) > 2 else None

    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if line == "[[package]]":
            if name and version and source.startswith("registry") and checksum:
                out.append((name, version, checksum))
            name, version, checksum, source = None, None, None, ""
        elif line.startswith("name = "):
            name = quoted(line)
        elif line.startswith("version = "):
            version = quoted(line)
        elif line.startswith("source = "):
            source = quoted(line) or ""
        elif line.startswith("checksum = "):
            checksum = quoted(line)
    if name and version and source.startswith("registry") and checksum:
        out.append((name, version, checksum))
    return out


def crate_file(name, version, checksum):
    dest = os.path.join(STORE, f"{name}-{version}.crate")
    if os.path.exists(dest):
        with open(dest, "rb") as f:
            if hashlib.sha256(f.read()).hexdigest() == checksum:
                return dest
    url = f"https://static.crates.io/crates/{name}/{name}-{version}.crate"
    for attempt in range(3):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": "pixelperch-setup"})
            with urllib.request.urlopen(req, timeout=90) as r:
                data = r.read()
            if hashlib.sha256(data).hexdigest() != checksum:
                print(f"  {name}-{version}: checksum mismatch, trying again", flush=True)
                continue
            with open(dest, "wb") as f:
                f.write(data)
            return dest
        except Exception as e:
            print(f"  {name}-{version} attempt {attempt + 1}: {e}", flush=True)
    return None


def unpack(path, name, version, checksum):
    target = os.path.join(VENDOR, f"{name}-{version}")
    marker = os.path.join(target, ".cargo-checksum.json")
    if os.path.exists(marker):
        return True
    with tarfile.open(path, "r:gz") as tar:
        try:
            tar.extractall(VENDOR, filter="data")
        except TypeError:
            tar.extractall(VENDOR)
    if not os.path.isdir(target):
        print(f"  {name}-{version}: the archive holds no such folder", flush=True)
        return False
    with open(marker, "w", encoding="utf-8") as f:
        f.write('{"files":{},"package":"%s"}' % checksum)
    return True


def main():
    wanted = {}
    for lock in [os.path.join(ROOT, "PixelPerch", "Cargo.lock"), os.path.join(ROOT, "Komet", "native", "Cargo.lock")]:
        for name, version, checksum in locked(lock):
            wanted[(name, version)] = checksum
    print(f"{len(wanted)} crates to vendor", flush=True)
    missing = []
    for i, ((name, version), checksum) in enumerate(sorted(wanted.items()), 1):
        path = crate_file(name, version, checksum)
        if not path or not unpack(path, name, version, checksum):
            missing.append(f"{name}-{version}")
        if i % 20 == 0:
            print(f"  {i}/{len(wanted)}", flush=True)
    print("missing: " + (", ".join(missing) if missing else "none"), flush=True)
    print("DONE" if not missing else "FAILED", flush=True)
    return 0 if not missing else 1


sys.exit(main())
