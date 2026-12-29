use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=apps");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in [
        "files", "reader", "terminal", "monitor", "settings", "gallery", "music", "profile",
        "projects", "timeline", "studio", "garage",
    ] {
        let result = Command::new(env::var_os("RUSTC").unwrap())
            .args([
                "--target",
                "wasm32-unknown-unknown",
                "--crate-type",
                "cdylib",
                "--edition=2024",
                "-Cpanic=abort",
                "-Copt-level=s",
                "-Clink-arg=-zstack-size=16384",
                "-Clink-arg=--max-memory=131072",
            ])
            .arg(format!("apps/{name}.rs"))
            .arg("-o")
            .arg(out.join(format!("{name}.wasm")))
            .status()
            .expect("launch rustc");
        assert!(result.success(), "could not build {name}.wasm");
    }
}
