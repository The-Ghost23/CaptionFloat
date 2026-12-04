fn main() {
    #[cfg(target_os = "macos")]
    {
        use std::{env, path::PathBuf, process::Command};
        let source = "../native/macos/ExtractAudio.swift";
        println!("cargo:rerun-if-changed={source}");
        let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("captionfloat-extract");
        let status = Command::new("xcrun")
            .args(["swiftc", "-parse-as-library", source, "-o"])
            .arg(&output)
            .status()
            .expect("could not launch the Swift compiler");
        assert!(
            status.success(),
            "could not build the video audio extractor"
        );
        println!(
            "cargo:rustc-env=CAPTIONFLOAT_EXTRACTOR={}",
            output.display()
        );
    }
    tauri_build::build();
}
