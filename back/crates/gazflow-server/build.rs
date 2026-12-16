use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GAZFLOW_BUILD_REVISION");
    let revision = env::var("GAZFLOW_BUILD_REVISION").unwrap_or_default();
    assert!(
        revision.is_empty()
            || revision.len() == 40
                && revision
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "GAZFLOW_BUILD_REVISION must be a full lowercase Git SHA or empty"
    );
    println!("cargo:rustc-env=GAZFLOW_BUILD_REVISION={revision}");
    println!(
        "cargo:rustc-env=GAZFLOW_BUILD_PROFILE={}",
        env::var("PROFILE").unwrap()
    );
}
