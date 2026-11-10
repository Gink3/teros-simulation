mod build_support;
use std::{env, path::Path, process::Command};

fn main() {
    for path in [
        "src",
        "data",
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "build_support.rs",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let root = env::var("CARGO_MANIFEST_DIR").expect("Cargo supplies the manifest directory");
    let (hash, count) = build_support::source_identity(Path::new(&root))
        .expect("Cannot fingerprint simulation build inputs");
    let rustc = Command::new(env::var_os("RUSTC").expect("Cargo supplies rustc"))
        .arg("--version")
        .output()
        .expect("Cannot identify Rust compiler");
    assert!(rustc.status.success(), "Rust compiler version query failed");
    let version = String::from_utf8(rustc.stdout).expect("Rust compiler version is UTF8");
    println!("cargo:rustc-env=TEROS_SOURCE_SHA256={hash}");
    println!("cargo:rustc-env=TEROS_SOURCE_FILES={count}");
    println!(
        "cargo:rustc-env=TEROS_BUILD_PROFILE={}",
        env::var("PROFILE").unwrap()
    );
    println!(
        "cargo:rustc-env=TEROS_BUILD_TARGET={}",
        env::var("TARGET").unwrap()
    );
    println!("cargo:rustc-env=TEROS_BUILD_RUSTC={}", version.trim());
}
