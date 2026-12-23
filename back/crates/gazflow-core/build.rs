//! Locates Ipopt and matches the width of its C `Bool` type.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GAZFLOW_IPOPT_DIR");
    println!("cargo:rustc-check-cfg=cfg(ipopt_byte_bool)");
    if env::var_os("CARGO_FEATURE_NLP_IPOPT").is_none() {
        return;
    }
    // Without this variable, the system linker and headers are used.
    let include = match env::var_os("GAZFLOW_IPOPT_DIR").map(PathBuf::from) {
        Some(dir) => {
            println!(
                "cargo:rustc-link-search=native={}",
                dir.join("lib").display()
            );
            dir.join("include")
        }
        None => PathBuf::from("/usr/include"),
    };
    let header = ["coin-or", "coin"]
        .iter()
        .map(|name| include.join(name).join("IpStdCInterface.h"))
        .find(|path| path.is_file())
        .unwrap_or_else(|| {
            panic!(
                "IpStdCInterface.h missing under {}, set GAZFLOW_IPOPT_DIR",
                include.display()
            )
        });
    println!("cargo:rerun-if-changed={}", header.display());
    let text = fs::read_to_string(&header).expect("unreadable Ipopt header");
    if text.contains("typedef bool") {
        println!("cargo:rustc-cfg=ipopt_byte_bool");
    } else {
        assert!(
            text.contains("typedef int Bool"),
            "unknown Bool type in {}",
            header.display()
        );
    }
}
