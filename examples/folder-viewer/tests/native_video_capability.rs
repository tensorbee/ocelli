//! F-310 AC1 and F-311 AC6. The viewer's `--native-video-capability` mode
//! prints one closed JSON line and exits without serving.
//!
//! On Linux, build.rs links the VA-API backend only when the libva development
//! files are present. A qualified build reports `vaapi` and an ordinary build
//! reports `none`, so the expectation is taken from the build script's own
//! marker rather than from the target name.

use std::io::Read;
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const VIEWER: &str = env!("CARGO_BIN_EXE_ocelli-folder-viewer");
const DEADLINE: Duration = Duration::from_secs(60);

struct Finished {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run(args: &[&str], port: u16) -> Result<Finished, String> {
    let mut child = Command::new(VIEWER)
        .args(args)
        .env("OCELLI_PORT", port.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("spawn: {error}"))?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            break status;
        }
        if started.elapsed() > DEADLINE {
            let _ = child.kill();
            let _ = child.wait();
            return Err("the viewer did not exit, so it served".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut stdout = String::new();
    let mut stderr = String::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_string(&mut stdout)
            .map_err(|error| error.to_string())?;
    }
    if let Some(mut err) = child.stderr.take() {
        err.read_to_string(&mut stderr)
            .map_err(|error| error.to_string())?;
    }
    Ok(Finished {
        code: status.code(),
        stdout,
        stderr,
    })
}

/// A port nothing holds now. The viewer is pointed at it, so a mode that
/// served would bind it, and binding it again afterwards shows nothing kept it.
fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|error| error.to_string())?;
    let port = listener
        .local_addr()
        .map_err(|error| error.to_string())?
        .port();
    drop(listener);
    Ok(port)
}

#[test]
fn viewer_capability_mode_prints_one_line_and_opens_no_listener() -> Result<(), String> {
    let port = free_port()?;
    let finished = run(&["--native-video-capability"], port)?;
    assert_eq!(finished.code, Some(0), "stderr: {}", finished.stderr);
    assert!(
        !finished.stdout.contains("http://"),
        "the mode announced a listener"
    );
    assert_eq!(finished.stdout.lines().count(), 1, "{}", finished.stdout);
    #[cfg(target_os = "linux")]
    {
        let expected = option_env!("OCELLI_NATIVE_VIDEO_BUILD").unwrap_or("none");
        if expected == "vaapi" {
            assert!(
                finished.stdout.starts_with(
                    "{\"schema\":\"ocelli-native-video-capability-v1\",\"backend\":\"vaapi\",\
                     \"registered\":true,\"primed\":"
                ),
                "{}",
                finished.stdout
            );
        } else {
            assert_eq!(
                finished.stdout,
                "{\"schema\":\"ocelli-native-video-capability-v1\",\"backend\":\"none\",\
                 \"registered\":false,\"primed\":null}\n"
            );
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    assert_eq!(
        finished.stdout,
        "{\"schema\":\"ocelli-native-video-capability-v1\",\"backend\":\"none\",\
         \"registered\":false,\"primed\":null}\n"
    );
    #[cfg(target_os = "macos")]
    assert!(
        finished.stdout.starts_with(
            "{\"schema\":\"ocelli-native-video-capability-v1\",\"backend\":\"videotoolbox\",\
             \"registered\":true,\"primed\":"
        ),
        "{}",
        finished.stdout
    );
    TcpListener::bind(("127.0.0.1", port))
        .map(drop)
        .map_err(|error| format!("port {port} is still held after the mode exited: {error}"))
}

#[test]
fn viewer_refuses_an_unknown_argument_with_usage() -> Result<(), String> {
    let finished = run(&["--serve-twice"], free_port()?)?;
    assert_eq!(finished.code, Some(2));
    assert_eq!(finished.stdout, "");
    assert_eq!(
        finished.stderr,
        "usage: ocelli-folder-viewer [--native-video-capability]\n"
    );
    Ok(())
}
