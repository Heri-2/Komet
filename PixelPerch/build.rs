// Embeds res/app.rc (Windows manifest: per-monitor DPI v2, long paths; the
// app icon).
fn main() {
    println!("cargo:rerun-if-changed=res/app.rc");
    println!("cargo:rerun-if-changed=res/app.manifest");
    println!("cargo:rerun-if-changed=res/pixelperch.ico");
    // Its DLLs come from System32 only: the setup runs in the downloads
    // folder, where anyone's DLL may lie, and asks for an administrator.
    // The flag is the MSVC linker's own; another toolchain has to manage.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    let rc = if std::env::var_os("CARGO_FEATURE_STORE").is_some() { store_resources() } else { "res/app.rc".into() };
    embed_resource::compile(rc, embed_resource::NONE)
        .manifest_required()
        .expect("failed to compile res/app.rc");
    carry_komet();
}

/// Komet, the Start menu, goes inside this program when it has been built
/// (`..\Komet\dist\Komet.exe`, or `PIXELPERCH_KOMET`): the setup then writes
/// it beside the app, so one download installs both and the app can start
/// it as its own program. An empty file stands in when there is none, and
/// the option stays off until one is put in its place.
fn carry_komet() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-env-changed=PIXELPERCH_KOMET");
    let mut found = Vec::new();
    // The Store's copy can write nothing into its own folder, which is
    // read-only; there the file is put in `[komet] path` by hand.
    if std::env::var_os("CARGO_FEATURE_STORE").is_none() {
        let beside = std::path::Path::new("..").join("Komet");
        let usual = [beside.join("dist").join("Komet.exe"), beside.join("native").join("dist").join("Komet.exe")];
        // Only when it is there: a path that never appears would have this
        // build script run, and the app rebuilt, on every build. A release
        // names the program in `PIXELPERCH_KOMET` instead, which counts as a
        // change even so.
        let paths = std::env::var_os("PIXELPERCH_KOMET").map(std::path::PathBuf::from).into_iter().chain(usual);
        for path in paths {
            // A small file is no program: a stray stub must not be carried.
            if let Ok(bytes) = std::fs::read(&path)
                && bytes.len() > 64 * 1024
            {
                println!("cargo:rerun-if-changed={}", path.display());
                found = bytes;
                break;
            }
        }
    }
    std::fs::write(out.join("komet.exe"), &found).expect("komet.exe in OUT_DIR");
}

/// The Store's package gives the app its identity, so its manifest names no
/// other package.
fn store_resources() -> std::path::PathBuf {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let here = std::env::current_dir().expect("the project's folder");
    let manifest = std::fs::read_to_string("res/app.manifest").expect("app.manifest");
    let kept: Vec<&str> = manifest.lines().filter(|l| !l.trim_start().starts_with("<msix ")).collect();
    assert_eq!(kept.len() + 1, manifest.lines().count(), "one <msix> line");
    std::fs::write(out.join("store.manifest"), kept.join("\n")).expect("store.manifest");
    let path = |p: std::path::PathBuf| p.display().to_string().replace('\\', "/");
    let rc = format!("1 24 \"{}\"\n1 ICON \"{}\"\n", path(out.join("store.manifest")), path(here.join("res/pixelperch.ico")));
    std::fs::write(out.join("store.rc"), rc).expect("store.rc");
    out.join("store.rc")
}
