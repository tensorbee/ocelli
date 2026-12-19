fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::var("CARGO_CFG_TARGET_OS")?.as_str() {
        "macos" => build_macos(),
        "linux" => build_linux(),
        _ => Ok(()),
    }
}

fn build_macos() -> Result<(), Box<dyn std::error::Error>> {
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

// The Linux backend links libva and libva-drm through the system's pkg-config
// development files. A build host without them produces the ordinary viewer,
// which reports no native video backend and keeps the portable route. The
// backend does not bundle libva or a driver.
fn build_linux() -> Result<(), Box<dyn std::error::Error>> {
    let libva = match pkg_config::Config::new()
        .cargo_metadata(false)
        .probe("libva-drm")
    {
        Ok(library) => library,
        Err(_) => {
            println!(
                "cargo:warning=native Linux video is not built because the libva development files were not found"
            );
            return Ok(());
        }
    };
    let mut compiler = cc::Build::new();
    for file in [
        "platform/va_decode.c",
        "platform/h264.c",
        "platform/hevc.c",
        "platform/register_va.c",
    ] {
        println!("cargo:rerun-if-changed={file}");
        compiler.file(file);
    }
    compiler
        .includes(&libva.include_paths)
        // gnu17 rather than c17: O_CLOEXEC is POSIX 2008, which strict c17
        // hides without a feature-test macro.
        .flag_if_supported("-std=gnu17")
        .flag_if_supported("-Wall")
        .flag_if_supported("-Wextra")
        .cargo_metadata(false)
        .try_compile("ocelli_native_video")?;
    for header in [
        "platform/native_video_abi.h",
        "platform/va_decode.h",
        "platform/h264.h",
        "platform/hevc.h",
        "platform/bitreader.h",
    ] {
        println!("cargo:rerun-if-changed={header}");
    }
    println!(
        "cargo:rustc-link-search=native={}",
        std::env::var("OUT_DIR")?
    );
    println!("cargo:rustc-link-lib=static:+whole-archive=ocelli_native_video");
    // Emit the VA libraries after the static archive so the linker resolves
    // the backend's references.
    for path in &libva.link_paths {
        println!("cargo:rustc-link-search=native={}", path.display());
    }
    for library in &libva.libs {
        println!("cargo:rustc-link-lib={library}");
    }
    println!("cargo:rustc-env=OCELLI_NATIVE_VIDEO_BUILD=vaapi");
    Ok(())
}
