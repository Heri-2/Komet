use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=komet.rc");
    println!("cargo:rerun-if-changed=assets/komet.ico");
    println!("cargo:rerun-if-changed=assets/komet.manifest");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let resource = out.join("komet-res.o");
    println!("cargo:rerun-if-env-changed=KOMET_WINDRES");
    let windres =
        env::var_os("KOMET_WINDRES").unwrap_or_else(|| "x86_64-w64-mingw32-windres.exe".into());
    let compiled = Command::new(windres)
        .args(["-i", "komet.rc", "-O", "coff", "-o"])
        .arg(&resource)
        .status();
    if !compiled.is_ok_and(|s| s.success()) {
        panic!("The resource compiler is unavailable. Run build-native.ps1 -InstallToolchain.");
    }
    println!("cargo:rustc-link-arg={}", resource.display());
}
