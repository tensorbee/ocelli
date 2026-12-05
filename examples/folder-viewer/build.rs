fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("CARGO_CFG_TARGET_OS")?.as_str() != "macos" {
        return Ok(());
    }
    let mut compiler = cc::Build::new();
    for file in [
        "platform/planes.c",
        "platform/session.c",
        "platform/register_video.c",
    ] {
        println!("cargo:rerun-if-changed={file}");
        compiler.file(file);
    }
    compiler
        .flag_if_supported("-std=c17")
        .flag_if_supported("-Wconversion")
        .cargo_metadata(false)
        .try_compile("ocelli_native_video")?;
    println!("cargo:rerun-if-changed=platform/planes.h");
    println!("cargo:rerun-if-changed=platform/native_video_abi.h");
    println!(
        "cargo:rustc-link-search=native={}",
        std::env::var("OUT_DIR")?
    );
    // Keep the object with the registration constructor in the normal executable.
    println!("cargo:rustc-link-lib=static:+whole-archive=ocelli_native_video");
    for framework in [
        "CoreFoundation",
        "CoreMedia",
        "CoreVideo",
        "IOSurface",
        "VideoToolbox",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    Ok(())
}
