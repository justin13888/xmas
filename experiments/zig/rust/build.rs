//! Build the Zig static library with `zig build` and link it.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("zig");
    let zig = std::env::var("ZIG").unwrap_or_else(|_| "zig".into());
    let status = Command::new(&zig)
        .current_dir(&root)
        .args(["build", "-Doptimize=ReleaseFast", "--prefix"])
        .arg(&out)
        .status()
        .unwrap_or_else(|e| panic!("could not run `{zig}`: {e}. Install Zig 0.17.1 (see experiments/zig/mise.toml)."));
    assert!(status.success(), "zig build failed");
    println!("cargo:rustc-link-search=native={}", out.join("lib").display());
    println!("cargo:rustc-link-lib=static=xmas_reiter");
    println!("cargo:rerun-if-changed=../src/reiter.zig");
    println!("cargo:rerun-if-changed=../build.zig");
}
