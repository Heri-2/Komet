import re
import urllib.request

text = urllib.request.urlopen("https://static.rust-lang.org/dist/channel-rust-stable.toml", timeout=30).read().decode("utf-8", "replace")

def block(pkg_path):
    start = text.find(pkg_path)
    if start < 0:
        return None
    return text[start:start + 700]

for path in ["[pkg.rust]\n", "[pkg.rust-std.target.x86_64-pc-windows-gnullvm]"]:
    b = block(path)
    print("==", path.strip())
    if not b:
        print("   not found")
        continue
    for key in ("version", "xz_url", "xz_hash"):
        m = re.search(key + r' = "(.*?)"', b)
        print("  ", key, "=", m.group(1) if m else "?")
