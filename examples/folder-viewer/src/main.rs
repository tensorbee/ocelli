//! Local page on 127.0.0.1. A wasm build of this package has no listener.
//!
//! With no arguments the viewer serves. `--native-video-capability` prints
//! the native video capability line and exits without a listener. Any other
//! argument is refused with a usage line and status 2.

#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        match args.as_slice() {
            [] => {
                if let Err(error) = ocelli_folder_viewer::serve() {
                    eprintln!("the local page could not start: {error}");
                    std::process::exit(1);
                }
            }
            [flag] if flag == "--native-video-capability" => {
                println!("{}", ocelli_folder_viewer::native_video_capability());
            }
            _ => {
                eprintln!("usage: ocelli-folder-viewer [--native-video-capability]");
                std::process::exit(2);
            }
        }
    }
}
