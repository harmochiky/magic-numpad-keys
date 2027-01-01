//! Adds the icon, the manifest and the version to the exe.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let out = Path::new(&std::env::var("OUT_DIR").expect("set by cargo")).join("app.res.o");
    let windres = Path::new("local/llvm-mingw/bin/x86_64-w64-mingw32-windres");
    assert!(windres.exists(), "run tools/setup-toolchain.sh first");
    // Not canonicalize: this is a link, and the tool looks at the name it was called by.
    let done = Command::new(std::path::absolute(windres).expect("a path"))
        .args(["app.rc", "-O", "coff", "-o"])
        .arg(&out)
        .current_dir("assets")
        .status();
    assert!(done.is_ok_and(|s| s.success()), "windres failed on assets/app.rc");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
