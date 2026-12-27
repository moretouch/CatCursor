fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/AppIcon.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/AppIcon.ico")
            .compile()
            .unwrap();
    }
    #[cfg(target_os = "macos")]
    build_appkit();
}

#[cfg(target_os = "macos")]
fn build_appkit() {
    use std::{env, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=macos/AppKit.m");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("Unsupported macOS architecture"),
    };
    let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("AppKit.o");
    let status = Command::new("xcrun")
        .args([
            "--sdk",
            "macosx",
            "clang",
            "-arch",
            arch,
            "-mmacosx-version-min=14.0",
            "-fobjc-arc",
            "-fblocks",
            "-O2",
            "-c",
            "macos/AppKit.m",
            "-o",
        ])
        .arg(&object)
        .status()
        .expect("Install Xcode command line tools");
    assert!(status.success(), "Cannot build AppKit bridge");
    println!("cargo:rustc-link-arg={}", object.display());
    println!("cargo:rustc-link-lib=objc");
    for framework in [
        "ServiceManagement",
        "AppKit",
        "Carbon",
        "ApplicationServices",
        "Foundation",
        "QuartzCore",
        "CoreGraphics",
        "CoreFoundation",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
