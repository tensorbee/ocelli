//! Loopback page. The browser chooses the folder and posts each file here.
//!
//! The listener binds `127.0.0.1` and prints only its URL. A request body is
//! not written to a log, and a response does not repeat a path. One connection
//! may carry several requests. Bytes past one body stay available for the next.

use std::io::{IoSlice, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use ocelli_pixel::{AutoWindowBasis, AutoWindowPool, VoiFunction};

use crate::cursor::{CURSOR_NUMBER_CHARS, POINT_WORD, cursor_json};
use crate::display::preview_display_frame_with_status;
use crate::held::{
    BodyPermit, CacheHandle, CachedFrame, FileId, Flight, GreyClaim, GreyGate, GreyHome,
    GreyWaiter, KEPT_INSPECT_CAP, PageToken, PreviewSource, SharedBytes, Viewer, ViewerConfig,
    Workspace, detach_grey, retire_bytes, with_decode_workspace,
};
use crate::held::{InflightCharge, SourceLease};
use crate::link::{
    CELLS, COUNT_FIELD_CHARS, LINK_SOURCES, SOURCE_WORD, TARGET_WORD, TOKEN_MAX_CHARS, link_json,
};
use crate::measure::{
    FREEFORM_POINT_CAP, HistogramForm, HistogramRefusal, LivewireRefusal, MeasureShape,
    histogram_json, livewire_json_with_scratch, measure_json_with_scratch, parse_livewire_body,
    parse_spline_body, region_extent, region_json, spline_json_with_scratch,
};
use crate::preview::{
    CornerTokens, PresentationExport, PreviewDecodeRefusal, ShutterState, decode_held,
    decode_held_with_status, decode_ticks, export_grayscale_presentation,
    headers_json_with_recorded_order, inspect_post, merge_worker_phases, note_lookup, note_write,
    phases, preview_frame_with_status, profiling, render_grayscale_presentation, render_held,
    reset_phases, validate_frame_request,
};
use crate::preview::{FRAME_LIST_CAP, UID_MAX_CHARS};
use crate::segmentation::{self, AcquiredSegFrame, BasePreview, NativeSegError};
use crate::series_window::{Folded, SeriesRefusal, fold, series_window};
use crate::value::value_json_with_scratch;
use crate::video_upload::{self, OwnedBuffer};
use crate::{
    CompareError, DisplayPreview, DisplayRequest, DisplayRequestError, FrameRequest, ImagePoint,
    Preview, PreviewError, SLICES, compare_json, conformance_json, headers_json, inspect_json,
    slice, window_function_from_token, window_preset_from_token,
};

const HEADER_CAP: usize = 16 * 1024;
/// One posted file. A multi-frame object arrives whole, so the cap is one
/// gibibyte rather than a single decoded frame.
const SCENE_BODY_CAP: usize = 8192;
const BODY_CAP: usize = 1024 * 1024 * 1024;
const PRESENTATION_STATE_CAP: usize = 4 * 1024 * 1024;
const PRESENTATION_OVERLAY_CAP: usize = 1024 * 1024;
/// DICWEB qido route declared-body cap: two mebibytes.
const DICWEB_QIDO_BODY_CAP: usize = 2 * 1024 * 1024;
/// DICWEB instance route declared-body cap: thirty-two mebibytes.
const DICWEB_INSTANCE_BODY_CAP: usize = 32 * 1024 * 1024;
const PAGE: &str = include_str!("page.html");
const MORE: &str = include_str!("more.html");
const USE_PAGE: &str = include_str!("use.html");
/// The one-line test-only bootstrap injected into the served viewer page
/// under the arming setting. The page's flag reader runs only when this has
/// set `window.__ocelliTestArming`, so the query flags are inert in every
/// production load whatever the query string carries.
const ARMING_BOOTSTRAP: &str = "<script>window.__ocelliTestArming=true;</script>\n";
/// The head marker the bootstrap rides in front of, so it has run before the
/// page's own scripts read the arming state.
const ARMING_HEAD: &str = "<head>\n";
/// The page's document module, F-215. It imports `@ocelli/core`, which the
/// page's import map sends to `/lib/`, and is loaded only by Save marks and
/// by a folder or file that holds a document.
const MARK_DOCUMENTS: &str = include_str!("mark-documents.mjs");
/// The three worker scripts, served as fixed GET routes from the checked-in
/// sources. `include_str!` makes the served bytes the tracked files
/// themselves, never a copy that can drift. The volume worker is F-203's,
/// loaded only when a cell enters an MPR mode.
const RENDER_WORKER: &str = include_str!("render-worker.js");
const DECODE_WORKER: &str = include_str!("decode-worker.js");
const VOLUME_WORKER: &str = include_str!("volume-worker.js");
const READ_TIMEOUT: Duration = Duration::from_secs(15);
const WRITE_TIMEOUT: Duration = Duration::from_secs(60);
/// Bytes read and discarded after a header-time refusal, the busy 503 among
/// them, so a client still sending its body is not answered with a reset.
///
/// The write half is shut before the drain, so the reply and the end of
/// stream reach the client whatever the body's size. A body above this cap
/// may still see its later writes refused once the socket closes.
const BUSY_DRAIN_CAP: usize = 64 * 1024;
const BUSY_DRAIN_WAIT: Duration = Duration::from_millis(200);

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
    frame: FrameRequest,
    file_id: Option<FileId>,
    /// The F-246 display headers as they arrived, `/preview` only.
    display: DisplayHeaders,
    /// `X-Ocelli-Page`, read only by `/file`.
    page: Option<PageToken>,
    /// F-310 amendment. `X-Ocelli-Hold: compare-<n>`, the page's compare
    /// number, read by `/file`, `/compare-hold` and `/metadata/compare`.
    compare_hold: Option<u32>,
    /// `X-Ocelli-Points`, read only by `/value`.
    points: PointsHeader,
    /// `X-Ocelli-Shape` as it arrived, read only by `/measure`.
    shape: Option<String>,
    /// `X-Ocelli-Region` as it arrived, read only by `/region`.
    region: Option<String>,
    /// Typed metadata for the two native DICOMweb POST routes, else `None`.
    dicweb: Option<DicwebRequestHeaders>,
    slide_media: Option<String>,
    video_reply: Option<Reply>,
    close: bool,
    /// Capacity charged to inflight for this body.
    body_charge: usize,
    /// `enter_body` ran for this request.
    body_counted: bool,
    /// Set when a worker allocated the body.
    body_slot: Option<BodyPermit>,
}

/// Inflight charge for one request body.
///
/// Drop releases whatever is still charged. `release_for_cache` releases it
/// before the bytes become visible in the LRU.
struct BodyCharge<'a> {
    viewer: &'a Viewer,
    bytes: usize,
    /// `enter_body` ran for this request.
    counted: bool,
    /// Worker slot for a pooled body. Drop releases it.
    slot: Option<BodyPermit>,
}

impl BodyCharge<'_> {
    fn release_for_cache(&mut self) {
        if self.bytes == 0 {
            return;
        }
        self.viewer.leave_inflight(self.bytes);
        self.bytes = 0;
    }
}

impl Drop for BodyCharge<'_> {
    fn drop(&mut self) {
        self.release_for_cache();
        if self.counted {
            self.viewer.leave_body();
            self.counted = false;
        }
    }
}

struct Grey {
    width: u32,
    height: u32,
    /// The drawn frame's source extent for a display reply, F-246. `None`
    /// keeps every reply at its own extent, so a target extent never
    /// overwrites a source dimension.
    source: Option<[u32; 2]>,
    frames: u32,
    /// `X-Ocelli-Auto-Window`, F-227: `series`, `image` or `none`.
    auto: &'static str,
    filter: Option<ocelli_compute::Filter>,
    shown_frame: u32,
    window_center: f32,
    window_width: f32,
    window_function: &'static str,
    inverted: bool,
    row_spacing: Option<String>,
    column_spacing: Option<String>,
    spacing_source: &'static str,
    pixel_aspect_ratio: Option<[i32; 2]>,
    edge_left: String,
    edge_right: String,
    edge_top: String,
    edge_bottom: String,
    edge_source: &'static str,
    slice_thickness: Option<String>,
    kvp: Option<String>,
    exposure_mas: Option<String>,
    exposure_source: &'static str,
    repetition_time: Option<String>,
    echo_time: Option<String>,
    calibration_source: &'static str,
    calibration_mm: Option<(f64, f64)>,
    window_index: Option<u32>,
    window_count: u32,
    channels: u8,
    palette_fallback: bool,
    icc: bool,
    /// Set overlay bits the drawn frame's mask carried, F-247.
    overlay_bits: u32,
    /// The drawn shutter outcome, F-247. The header writes the state's
    /// token, and a refusal writes `refused-<token>`.
    shutter_state: ShutterState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HtmlPage {
    Image,
    Use,
    More,
}

impl HtmlPage {
    const fn source(self) -> &'static str {
        match self {
            Self::Image => PAGE,
            Self::Use => USE_PAGE,
            Self::More => MORE,
        }
    }
}

struct Reply {
    status: u16,
    content_type: &'static str,
    error: Option<&'static str>,
    grey: Option<Box<Grey>>,
    body: Vec<u8>,
    source: Option<&'static str>,
    statistics_provider: Option<crate::statistics::StatisticsProvider>,
    file_id: Option<String>,
    held_flag: Option<u8>,
    html_page: Option<HtmlPage>,
    /// The worker policy is served on the two worker script responses only.
    worker_policy: bool,
    owner: Option<Box<ReplyOwner>>,
}

/// One concrete delivery owner. JSON and waveform bodies keep their
/// collected capacity charged, while video streams borrow their allocation
/// through the existing source lease. A library reply holds the shared
/// immutable bytes its file was last read into and borrows them for the
/// write, so no reply copies them again.
enum ReplyOwner {
    Stream(SourceLease),
    /// The served library bytes of [`library_reply`]'s bounded cache, shared
    /// by every reply for one file.
    Library(std::sync::Arc<[u8]>),
    Body {
        _charge: InflightCharge,
    },
    Segmentation {
        _reservation: InflightCharge,
        _inflight: InflightCharge,
    },
    SegExport {
        skipped: String,
        mapping: String,
        _reservation: InflightCharge,
        _inflight: InflightCharge,
    },
    UnsupportedMatrix(u16),
    /// The static structure name an MPEG-2 decode refused, F-242.
    Mpeg2Reason(&'static str),
}
impl Reply {
    fn bytes(&self) -> &[u8] {
        match self.owner.as_deref() {
            Some(ReplyOwner::Stream(source)) => source.stream(),
            Some(ReplyOwner::Library(bytes)) => bytes,
            _ => &self.body,
        }
    }
}

enum ReadStop {
    Io(std::io::Error),
    Reply(Reply),
    CleanClose,
}

/// Bind `127.0.0.1` and serve until the process stops.
///
/// The port is ephemeral unless `OCELLI_PORT` is set, so a fixed address can
/// be bookmarked and a second copy fails to bind instead of starting beside
/// the first. A set value that is not a port number, empty included, is
/// refused rather than read as unset. The cache budget is `OCELLI_CACHE_MIB`,
/// or 256 MiB when that variable is unset.
///
/// # Errors
///
/// Returns the listener error when the socket cannot be opened, and an
/// `InvalidInput` error when `OCELLI_PORT` or `OCELLI_CACHE_MIB` is not usable.
pub fn serve() -> std::io::Result<()> {
    let config = ViewerConfig::from_env()?;
    let studies = std::env::var_os("OCELLI_VIEWER_STUDIES_SERVICE_URL");
    let wado = std::env::var_os("OCELLI_VIEWER_WADO_URI_URL");
    let mut dicomweb =
        crate::dicomweb::viewer_dicomweb_config_from_os(studies.as_deref(), wado.as_deref())?;
    let annotations = std::env::var_os("OCELLI_VIEWER_ANNOTATIONS_STUDIES_URL");
    let ai = std::env::var_os("OCELLI_VIEWER_AI_STUDIES_URL");
    if let Some(config) = &mut dicomweb {
        config.annotations = crate::dicomweb::StudyArchive::from_os(annotations.as_deref())?;
        config.ai = crate::dicomweb::StudyArchive::from_os(ai.as_deref())?;
    } else if annotations.is_some() || ai.is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "a study result archive requires a configured image archive",
        ));
    }
    let room_origin = match std::env::var("OCELLI_COLLABORATION_ORIGIN") {
        Ok(origin) => Some(collaboration_origin(&origin)?),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => return Err(invalid_collaboration_origin()),
    };
    let listener = TcpListener::bind(("127.0.0.1", chosen_port()?))?;
    let addr = listener.local_addr()?;
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    let _ = crate::native_video::prime();
    let mut viewer = Viewer::server(config);
    viewer.enable_native_platform_video();
    let viewer = Arc::new(viewer);
    start_census_log(&viewer);
    println!("http://{addr}/");
    std::io::stdout().flush()?;
    serve_on_in(
        listener,
        Arc::new(ServeContext::configured(viewer, dicomweb, room_origin)),
    )
}

/// Append a schedule line every 20 ms when `OCELLI_CENSUS_LOG` names a file.
///
/// Diagnostic only. Unset leaves the process unchanged.
fn start_census_log(viewer: &Arc<Viewer>) {
    let Ok(path) = std::env::var("OCELLI_CENSUS_LOG") else {
        return;
    };
    if path.is_empty() {
        return;
    }
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&path)
    else {
        return;
    };
    let viewer = Arc::clone(viewer);
    std::thread::spawn(move || {
        let started = Instant::now();
        let _ = file.write_all(
            b"ms decode_threads peak_decodes decodes_now body_threads peak_bodies bodies_now used inflight grey grey_replies workspace free files frames peak_used peak_inflight peak_workspace peak_files peak_frames\n",
        );
        loop {
            let memory = viewer.memory_census();
            let (decode_threads, peak_decodes, decodes_now) = crate::preview::decode_schedule();
            let (body_threads, peak_bodies, bodies_now) = viewer.body_schedule();
            let (peak_used, peak_inflight, peak_workspace, peak_files, peak_frames) =
                viewer.census_peaks();
            let line = format!(
                "{ms} {decode_threads} {peak_decodes} {decodes_now} {body_threads} {peak_bodies} {bodies_now} {used} {inflight} {grey} {grey_replies} {workspace} {free} {files} {frames} {peak_used} {peak_inflight} {peak_workspace} {peak_files} {peak_frames}\n",
                ms = started.elapsed().as_millis(),
                used = memory.pressure.used,
                inflight = memory.inflight,
                grey = memory.grey,
                grey_replies = memory.grey_replies,
                workspace = memory.workspace,
                free = memory.free,
                files = memory.files,
                frames = memory.frames,
            );
            if file.write_all(line.as_bytes()).is_err() {
                return;
            }
            let _ = file.flush();
            std::thread::sleep(Duration::from_millis(20));
        }
    });
}

/// Accept connections on an existing listener. Does not print.
///
/// # Errors
///
/// Returns the listener error when accepting fails hard enough to end the loop.
/// A single failed accept is skipped.
pub fn serve_on(listener: TcpListener, viewer: Arc<Viewer>) -> std::io::Result<()> {
    serve_on_in(listener, Arc::new(ServeContext::local(viewer)))
}

/// Per-context serving state shared across accept threads.
struct ServeContext {
    viewer: Arc<Viewer>,
    dicomweb: Option<crate::dicomweb::ViewerDicomwebConfig>,
    room_origin: Option<String>,
    main_policy: Option<String>,
}

impl ServeContext {
    fn local(viewer: Arc<Viewer>) -> Self {
        Self {
            viewer,
            dicomweb: None,
            room_origin: None,
            main_policy: None,
        }
    }

    fn configured(
        viewer: Arc<Viewer>,
        dicomweb: Option<crate::dicomweb::ViewerDicomwebConfig>,
        room_origin: Option<String>,
    ) -> Self {
        // The armed page's policy is computed over the armed page text, the
        // bytes with the injected bootstrap, so the inline hashes cover it.
        // The unarmed page's bytes and its policy are unchanged.
        let mut origins = Vec::new();
        if let Some(config) = &dicomweb {
            origins.push(config.connect_origin.clone());
            for archive in [&config.annotations, &config.ai].into_iter().flatten() {
                if !origins.contains(&archive.origin) {
                    origins.push(archive.origin.clone());
                }
            }
        }
        if let Some(origin) = &room_origin
            && !origins.contains(origin)
        {
            origins.push(origin.clone());
        }
        let main_policy = (!origins.is_empty()).then(|| {
            crate::csp::configured_main_policy(served_page_source(HtmlPage::Image), &origins, true)
        });
        Self {
            viewer,
            dicomweb,
            room_origin,
            main_policy,
        }
    }
}

fn invalid_collaboration_origin() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "OCELLI_COLLABORATION_ORIGIN requires an exact HTTPS origin or a loopback HTTP origin",
    )
}

fn collaboration_origin(value: &str) -> std::io::Result<String> {
    let origin = crate::dicomweb::validate_full_http_url(value)
        .map_err(|()| invalid_collaboration_origin())?;
    let loopback = ["http://127.0.0.1", "http://localhost"].iter().any(|host| {
        origin == *host
            || origin
                .strip_prefix(host)
                .is_some_and(|port| port.starts_with(':'))
    });
    if origin != value || (!origin.starts_with("https://") && !loopback) {
        return Err(invalid_collaboration_origin());
    }
    Ok(origin)
}

/// Accept connections on an existing listener. Does not print.
///
/// # Errors
///
/// Returns the listener error when accepting fails hard enough to end the loop.
/// A single failed accept is skipped.
fn serve_on_in(listener: TcpListener, context: Arc<ServeContext>) -> std::io::Result<()> {
    for incoming in listener.incoming() {
        let Ok(stream) = incoming else {
            continue;
        };
        let context = Arc::clone(&context);
        std::thread::spawn(move || {
            let _ = handle_connection_in(stream, &context);
        });
    }
    Ok(())
}

/// Serve requests on one connection until it closes or sits idle.
///
/// A connection past the cap gets 503 and is closed without taking a slot.
///
/// # Errors
///
/// Returns an I/O error when the socket fails before a response is written.
/// A clean end of stream after a response is success.
fn handle_connection_in(stream: TcpStream, context: &ServeContext) -> std::io::Result<()> {
    handle_connection_view(
        stream,
        &context.viewer,
        context.dicomweb.as_ref(),
        context.room_origin.as_deref(),
        context.main_policy.as_deref(),
    )
}

fn chosen_port() -> std::io::Result<u16> {
    match std::env::var("OCELLI_PORT") {
        Ok(text) => text.trim().parse::<u16>().map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "OCELLI_PORT is not a port number",
            )
        }),
        Err(std::env::VarError::NotPresent) => Ok(0),
        Err(std::env::VarError::NotUnicode(_)) => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "OCELLI_PORT is not a port number",
        )),
    }
}

/// Read one request and write one response, then close.
///
/// The cache budget is zero, so nothing is held. Callers that already shut
/// the write half down still observe one response.
///
/// # Errors
///
/// Returns an I/O error when the socket fails before a response is written.
pub fn handle_connection(stream: TcpStream) -> std::io::Result<()> {
    let viewer = Viewer::new(ViewerConfig { cache_bytes: 0 });
    connection_session(
        stream,
        &viewer,
        Duration::from_secs(60),
        true,
        None,
        None,
        None,
    )
}

/// Serve requests on one connection until it closes or sits idle.
///
/// A connection past the cap gets 503 and is closed without taking a slot.
///
/// # Errors
///
/// Returns an I/O error when the socket fails before a response is written.
/// A clean end of stream after a response is success.
pub fn handle_connection_with(stream: TcpStream, viewer: &Viewer) -> std::io::Result<()> {
    handle_connection_view(stream, viewer, None, None, None)
}

/// Connection handling body keyed on the viewer. The optional dicomweb config enables the GET
/// /dicweb/config reply and the two native POST routes, and changes no page. The main policy is
/// the only setting that changes the Image page header.
///
/// # Errors
///
/// Returns an I/O error when the socket fails before a response is written.
fn handle_connection_view(
    mut stream: TcpStream,
    viewer: &Viewer,
    dicomweb: Option<&crate::dicomweb::ViewerDicomwebConfig>,
    room_origin: Option<&str>,
    main_policy: Option<&str>,
) -> std::io::Result<()> {
    if !viewer.acquire_connection() {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
        let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
        let mut pending = Vec::new();
        // Headers only. The 503 is closed as every header-time refusal is,
        // write half first and then the declared body discarded, and the
        // body is never copied into a buffer of its own.
        let got_headers = match read_header_bytes(&mut stream, &mut pending) {
            Ok(_) | Err(ReadStop::Reply(_)) => true,
            Err(ReadStop::CleanClose) | Err(ReadStop::Io(_)) => false,
        };
        if got_headers {
            let reply = busy_reply();
            let _ = write_reply(&mut stream, &reply, false, main_policy);
            close_refused(&mut stream, &pending);
        }
        return Ok(());
    }
    let _guard = ConnectionGuard { viewer };
    connection_session(
        stream,
        viewer,
        READ_TIMEOUT,
        false,
        dicomweb,
        room_origin,
        main_policy,
    )
}

struct ConnectionGuard<'a> {
    viewer: &'a Viewer,
}

impl Drop for ConnectionGuard<'_> {
    fn drop(&mut self) {
        self.viewer.release_connection();
    }
}

fn connection_session(
    mut stream: TcpStream,
    viewer: &Viewer,
    read_timeout: Duration,
    one_request: bool,
    dicomweb: Option<&crate::dicomweb::ViewerDicomwebConfig>,
    room_origin: Option<&str>,
    main_policy: Option<&str>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(read_timeout))?;
    stream.set_write_timeout(Some(WRITE_TIMEOUT))?;
    let mut pending = PendingRead {
        bytes: Vec::new(),
        charge: InflightCharge::empty(viewer.inflight_counter()),
    };
    let mut handled = 0_usize;
    loop {
        let request = match read_request_charged(
            &mut stream,
            &mut pending.bytes,
            handled,
            viewer,
            &mut pending.charge,
        ) {
            Ok(request) => request,
            Err(ReadStop::CleanClose) => return Ok(()),
            Err(ReadStop::Io(error)) => return Err(error),
            Err(ReadStop::Reply(reply)) => {
                write_reply(&mut stream, &reply, false, main_policy)?;
                close_refused(&mut stream, &pending.bytes);
                return Ok(());
            }
        };
        let close = one_request || request.close;
        if profiling() {
            reset_phases();
        }
        let mut request = request;
        let mut charge = BodyCharge {
            viewer,
            bytes: request.body_charge,
            counted: request.body_counted,
            slot: request.body_slot.take(),
        };
        let (mut reply, home) =
            if request.method == "GET" && request.path == "/collaboration/config" {
                retire_request_body(&charge, request.body);
                (dicweb_json_reply(&serde_json::json!(room_origin)), None)
            } else if request.method == "GET" && request.path == "/dicweb/study-sources" {
                let sources = dicomweb.map(|config| {
                    serde_json::json!({
                        "annotations": config.annotations.as_ref().map(|archive| &archive.studies),
                        "ai": config.ai.as_ref().map(|archive| &archive.studies),
                    })
                });
                retire_request_body(&charge, request.body);
                (
                    dicweb_json_reply(&sources.unwrap_or(serde_json::Value::Null)),
                    None,
                )
            } else if request.method == "POST" && request.path.starts_with("/study-result/") {
                let reply = dicomweb.map_or_else(
                    || text_reply(404, None, "not found"),
                    |config| study_result_reply(viewer, &request, config),
                );
                retire_request_body(&charge, request.body);
                (reply, None)
            } else if request.path.starts_with("/slide/") {
                let reply = dicomweb.map_or_else(
                    || text_reply(404, None, "not found"),
                    |config| slide_reply(viewer, &request, config),
                );
                retire_request_body(&charge, request.body);
                (reply, None)
            } else if request.method == "GET" && request.path == "/dicweb/config" {
                match dicomweb {
                    Some(config) => {
                        let reply = dicweb_json_reply(&serde_json::json!({
                            "studiesServiceUrl": config.studies_service_url,
                            "wadoUriUrl": config.wado_uri_url,
                        }));
                        retire_request_body(&charge, request.body);
                        (reply, None)
                    }
                    None => {
                        // An unconfigured viewer still answers the page's silent
                        // probe, with a JSON null body instead of a missing route,
                        // so a page load never logs a 404 for it.
                        let reply = dicweb_json_reply(&serde_json::Value::Null);
                        retire_request_body(&charge, request.body);
                        (reply, None)
                    }
                }
            } else if request.method == "POST"
                && (request.path == "/dicweb/qido" || request.path == "/dicweb/instance")
                && dicomweb.is_none()
            {
                // A local-only viewer refuses the native DICOMweb POST routes
                // with a 404. The page never shows the remote source without a
                // configured service, so the native parser is not reachable
                // through them.
                retire_request_body(&charge, request.body);
                (text_reply(404, None, "not found"), None)
            } else {
                route(viewer, request, Some(&stream), &mut charge)
            };
        drop(charge);
        let write_started = profiling().then(Instant::now);
        let written = write_reply(&mut stream, &reply, !close, main_policy);
        if let Some(home) = home {
            // The write is done or failed, so the grey goes home and its
            // claim with it.
            home.restore_grey(std::mem::take(&mut reply.body));
        } else if reply.grey.is_some() && reply.owner.is_none() {
            viewer.recycle_grey(std::mem::take(&mut reply.body));
        }
        written?;
        if let Some(started) = write_started {
            note_write(started.elapsed().as_micros());
            log_phases();
        }
        handled = handled.saturating_add(1);
        if close {
            return Ok(());
        }
    }
}

fn route(
    viewer: &Viewer,
    mut request: Request,
    stream: Option<&TcpStream>,
    charge: &mut BodyCharge<'_>,
) -> (Reply, Option<GreyHome>) {
    if let Some(reply) = request.video_reply.take() {
        return (reply, None);
    }
    if request.method == "POST" && request.body.len() > BODY_CAP {
        retire_request_body(charge, request.body);
        return (
            text_reply(400, Some("body"), "the preview request is too large"),
            None,
        );
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", _) => {
            let reply = get_reply(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/annotation-correlation") => {
            let reply = crate::correlation::reply(viewer, &request.body).map_or_else(
                || {
                    text_reply(
                        400,
                        Some("invalid-correlation"),
                        "The point correspondence was refused.",
                    )
                },
                |reply| dicweb_json_reply(&reply),
            );
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/viewport-scene") => {
            let reply = viewport_scene_reply(viewer, &request.body);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/preview") => preview_route(viewer, request, stream, charge),
        ("POST", "/seg-edit") => {
            let reply = seg_edit_action(viewer, &request, stream);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/seg-export") => {
            let reply = seg_edit_export(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/overlay/acquired") => {
            let reply = acquired_seg_action(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/presentation-state" | "/presentation-state/export") => {
            (presentation_route(viewer, request, stream, charge), None)
        }
        ("POST", "/waveform") => (waveform_route(viewer, request, stream, charge), None),
        ("POST", "/file") => (file_route(viewer, request, charge), None),
        ("POST", "/value") => {
            let reply = value_route(viewer, &request, stream);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/measure") => {
            let reply = measure_route(viewer, &request, stream);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/histogram") => {
            let reply = histogram_route(viewer, &request, stream);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/link") => {
            let reply = link_route(&request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/time-groups") => {
            let reply = time_groups_route(&request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/cursor") => {
            let reply = cursor_route(&request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/inspect") => {
            let reply = inspect_route(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/region") => {
            let reply = region_route(viewer, &request, stream);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/headers") => {
            let reply = headers_route(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/metadata/compare") => {
            let reply = compare_route(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/compare-hold") => {
            let reply = compare_hold_route(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/conformance") => {
            let reply = conformance_route(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/forget") => {
            let reply = forget_route(viewer, &request);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/series-window") => {
            let reply = series_window_route(viewer, &request, stream);
            retire_request_body(charge, request.body);
            (reply, None)
        }
        ("POST", "/dicweb/qido") => {
            let reply = dicweb_route(request, charge);
            (reply, None)
        }
        ("POST", "/dicweb/instance") => {
            let reply = dicweb_route(request, charge);
            (reply, None)
        }
        _ => {
            retire_request_body(charge, request.body);
            (text_reply(404, None, "not found"), None)
        }
    }
}

/// Free a request body on the thread that allocated it.
///
/// A pooled body was allocated by a worker, so its bytes go back there
/// through the retire channel. A body the connection thread allocated is
/// dropped here, which is the same thread.
fn retire_request_body(charge: &BodyCharge<'_>, body: Vec<u8>) {
    match charge.slot.as_ref() {
        Some(slot) => retire_bytes(&slot.retire(), body),
        None => drop(body),
    }
}

/// Typed request metadata for the native DICOMweb POST routes.
enum DicwebRequestHeaders {
    Qido(QidoRequestHeaders),
    Instance(InstanceRequestHeaders),
}

/// Most bytes a serialized DICOMweb reply may occupy.
const DICWEB_JSON_LIMIT: usize = 16 * 1024 * 1024;

/// Bounded sink for serialized DICOMweb JSON.
struct JsonSink {
    body: Vec<u8>,
}

impl std::io::Write for JsonSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let room = DICWEB_JSON_LIMIT.saturating_sub(self.body.len());
        if buf.len() > room {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "dicweb json limit",
            ));
        }
        self.body.try_reserve_exact(buf.len()).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::OutOfMemory, "dicweb json reserve")
        })?;
        self.body.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Serialize a DICOMweb reply under `DICWEB_JSON_LIMIT` while writing.
fn dicweb_json_reply(value: &serde_json::Value) -> Reply {
    let mut sink = JsonSink { body: Vec::new() };
    match serde_json::to_writer(&mut sink, value) {
        Ok(()) => bare(200, "application/json", sink.body),
        Err(_) => dicweb_refusal_reply(DicwebRefusal::AllocationRefused),
    }
}

/// Recognize the two native POST paths from the first request line only.
///
/// The line is not retained and no header value is returned. This lets a
/// malformed general header on a native path refuse without leaking the
/// preview text form, and without weakening `parse_header`.
fn native_dicweb_post(header: &str) -> bool {
    let Some(line) = header.split("\r\n").next() else {
        return false;
    };
    let mut parts = line.split(' ');
    match (parts.next(), parts.next()) {
        (Some("POST"), Some(raw_path)) => {
            let path = match raw_path.split('?').next() {
                Some(bare) => bare,
                None => raw_path,
            };
            path == "/dicweb/qido" || path == "/dicweb/instance"
        }
        _ => false,
    }
}

/// Parse the typed metadata for one native DICOMweb POST path.
fn parse_dicweb_headers(path: &str, header: &str) -> Result<DicwebRequestHeaders, DicwebRefusal> {
    match path {
        "/dicweb/qido" => parse_qido_request_headers(header)
            .map(DicwebRequestHeaders::Qido)
            .map_err(DicwebRefusal::from),
        "/dicweb/instance" => parse_instance_request_headers(header)
            .map(DicwebRequestHeaders::Instance)
            .map_err(DicwebRefusal::from),
        _ => Err(DicwebRefusal::InvalidRequest),
    }
}

/// Serve one native DICOMweb POST route and free its body on this thread.
///
/// The body is borrowed by the projection helper, so the same `Vec` is
/// retired after the helper returns. The charge stays live through parse
/// and hash, and no raw header or body copy is retained in the reply.
fn dicweb_route(request: Request, charge: &mut BodyCharge<'_>) -> Reply {
    let reply = match (request.path.as_str(), request.dicweb) {
        ("/dicweb/qido", Some(DicwebRequestHeaders::Qido(headers))) => {
            match crate::dicomweb::qido_reply(
                &request.body,
                &headers.scope,
                &headers.source_nonce,
                headers.generation,
            ) {
                Ok(value) => dicweb_json_reply(&value),
                Err(error) => dicweb_refusal_reply(error.into()),
            }
        }
        ("/dicweb/instance", Some(DicwebRequestHeaders::Instance(headers))) => {
            match crate::dicomweb::instance_reply(
                &request.body,
                &headers.boundary,
                &headers.identity,
                &headers.source_nonce,
                headers.generation,
            ) {
                Ok(value) => dicweb_json_reply(&value),
                Err(error) => dicweb_refusal_reply(error.into()),
            }
        }
        _ => dicweb_refusal_reply(DicwebRefusal::InvalidRequest),
    };
    retire_request_body(charge, request.body);
    reply
}

fn viewport_scene_reply(viewer: &Viewer, body: &[u8]) -> Reply {
    use ocelli_viewport::scene::{Layout, Scene, Source};
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Change {
        previous: Option<Scene>,
        layout: Layout,
    }
    let admit = || {
        let change = serde_json::from_slice::<Change>(body).ok()?;
        let scene = change.layout.admit(change.previous.as_ref()).ok()?;
        let mut slides = scene
            .placements
            .iter()
            .filter_map(|slot| match &slot.source {
                Source::Pyramid { id, frame } => Some((id, frame)),
                _ => None,
            });
        let (id, frame) = slides.next()?;
        if slides.next().is_some()
            || !scene
                .placements
                .iter()
                .any(|slot| matches!(slot.source, Source::Volume { .. }))
            || Some(
                viewer
                    .slides
                    .lock()
                    .ok()?
                    .get(id)
                    .ok()?
                    .frame_of_reference_uid(),
            ) != frame.as_deref()
        {
            return None;
        }
        serde_json::to_vec(&scene).ok()
    };
    if let Some(bytes) = admit() {
        bare(200, "application/json", bytes)
    } else {
        text_reply(
            400,
            Some("invalid-scene"),
            "The viewport layout was refused.",
        )
    }
}

fn slide_body_cap(path: &str) -> usize {
    if path.starts_with("/slide/open/") {
        crate::slide::METADATA_MAX
    } else if path.starts_with("/slide/frame/") || path.starts_with("/slide/blend-input/") {
        crate::slide::RESPONSE_MAX
    } else if path.starts_with("/slide/profile/") || path.starts_with("/slide/blend-profile/") {
        crate::slide::PROFILE_RESPONSE_MAX
    } else if path.starts_with("/slide/blend-plan/") {
        4096
    } else {
        512
    }
}

fn slide_refusal(error: crate::slide::Error) -> Reply {
    use crate::slide::Error;
    let (status, code) = match error {
        Error::Invalid => (400, "invalid-slide"),
        Error::Scope => (409, "slide-scope"),
        Error::NotFound => (404, "slide-not-found"),
        Error::Budget => (413, "slide-budget"),
    };
    text_reply(status, Some(code), "The whole-slide request was refused.")
}

fn slide_reply(
    viewer: &Viewer,
    request: &Request,
    config: &crate::dicomweb::ViewerDicomwebConfig,
) -> Reply {
    use crate::slide::{Error, Session};
    let run = || -> Result<Reply, Error> {
        let mut path = request.path.split('/').skip(2);
        let operation = path.next().ok_or(Error::Invalid)?;
        let nonce = path
            .next()
            .filter(|token| crate::dicomweb::qido_nonce_is_valid(token))
            .ok_or(Error::Invalid)?;
        let lock = || viewer.slides.lock().map_err(|_| Error::NotFound);
        match (
            request.method.as_str(),
            operation,
            path.collect::<Vec<_>>().as_slice(),
        ) {
            ("POST", "open", [study, series])
                if crate::dicomweb::is_valid_uid(study)
                    && crate::dicomweb::is_valid_uid(series) =>
            {
                let ticket = lock()?.begin(nonce)?;
                let source =
                    Session::new(&request.body, study, series, &config.studies_service_url);
                let opened = lock()?.finish(nonce, &ticket, source)?;
                Ok(dicweb_json_reply(&opened))
            }
            ("POST", "reserve", []) if request.body.is_empty() => {
                lock()?.reserve(nonce)?;
                Ok(bare(200, "application/octet-stream", Vec::new()))
            }
            ("POST", "close", []) if request.body.is_empty() => {
                lock()?.close(nonce);
                Ok(bare(200, "application/octet-stream", Vec::new()))
            }
            ("POST", "plan", []) => {
                let camera = serde_json::from_slice(&request.body).map_err(|_| Error::Invalid)?;
                let mut sessions = lock()?;
                let plan = sessions.get(nonce)?.plan(camera)?;
                let bytes = serde_json::to_vec(&plan).map_err(|_| Error::Invalid)?;
                Ok(bare(200, "application/json", bytes))
            }
            ("POST", "blend-plan", []) => {
                let plan = serde_json::from_slice(&request.body).map_err(|_| Error::Invalid)?;
                let bytes = lock()?.get(nonce)?.blend_plan(plan)?;
                Ok(bare(200, "application/json", bytes))
            }
            ("POST", "blend-profile", [sop, channel]) if crate::dicomweb::is_valid_uid(sop) => {
                let channel = channel.parse::<usize>().map_err(|_| Error::Invalid)?;
                let reply = request
                    .slide_media
                    .as_deref()
                    .filter(|_| !request.body.is_empty())
                    .map(|media| (request.body.as_slice(), media));
                let status = lock()?.get(nonce)?.blend_profile(sop, channel, reply)?;
                Ok(dicweb_json_reply(&serde_json::json!({ "status": status })))
            }
            (method @ ("GET" | "POST"), "blend-input", [revision, group, input]) => {
                let revision = revision.parse::<u64>().map_err(|_| Error::Invalid)?;
                let group = group.parse::<usize>().map_err(|_| Error::Invalid)?;
                let input = input.parse::<usize>().map_err(|_| Error::Invalid)?;
                let reply = if method == "POST" {
                    Some((
                        request.body.as_slice(),
                        request.slide_media.as_deref().ok_or(Error::Invalid)?,
                    ))
                } else {
                    None
                };
                let found = lock()?.get(nonce)?.blend_input(
                    revision,
                    group,
                    input,
                    reply,
                    &config.studies_service_url,
                )?;
                Ok(bare(
                    if found { 200 } else { 204 },
                    "application/octet-stream",
                    Vec::new(),
                ))
            }
            ("GET", "blend", [revision, group]) => {
                let revision = revision.parse::<u64>().map_err(|_| Error::Invalid)?;
                let group = group.parse::<usize>().map_err(|_| Error::Invalid)?;
                let work = lock()?.get(nonce)?.blend_work(revision, group)?;
                Ok(bare(200, "application/octet-stream", work.draw()?))
            }
            ("POST", "profile", [sop]) if crate::dicomweb::is_valid_uid(sop) => {
                let mut sessions = lock()?;
                let source = sessions.get(nonce)?;
                let reply = (!request.body.is_empty())
                    .then_some(
                        request
                            .slide_media
                            .as_deref()
                            .map(|media| (request.body.as_slice(), media)),
                    )
                    .flatten();
                let status = source.settle_profile(sop, reply)?;
                Ok(dicweb_json_reply(&serde_json::json!({ "status": status })))
            }
            (method @ ("GET" | "POST"), "frame", [sop, frame])
                if crate::dicomweb::is_valid_uid(sop) =>
            {
                let frame = frame
                    .parse::<u32>()
                    .ok()
                    .filter(|frame| *frame > 0)
                    .ok_or(Error::Invalid)?;
                let mut sessions = lock()?;
                let source = sessions.get(nonce)?;
                let pixels = if method == "GET" {
                    let Some(pixels) = source.cached(sop, frame) else {
                        return Ok(bare(204, "application/octet-stream", Vec::new()));
                    };
                    pixels
                } else {
                    source.admit(
                        sop,
                        frame,
                        &request.body,
                        request.slide_media.as_deref().ok_or(Error::Invalid)?,
                        &config.studies_service_url,
                    )?
                };
                Ok(shared(200, "application/octet-stream", pixels))
            }
            _ => Err(Error::NotFound),
        }
    };
    run().unwrap_or_else(slide_refusal)
}

fn study_result_reply(
    viewer: &Viewer,
    request: &Request,
    config: &crate::dicomweb::ViewerDicomwebConfig,
) -> Reply {
    let run = || {
        let mut route = request.path.split('/').skip(2);
        let kind = route.next()?;
        let identity = [route.next()?, route.next()?, route.next()?];
        match (kind, route.next(), route.next()) {
            ("ann", Some(nonce), None)
                if config.annotations.is_some() && crate::dicomweb::qido_nonce_is_valid(nonce) =>
            {
                crate::study_results::result(
                    &request.body,
                    identity,
                    kind,
                    Some((&viewer.slides, nonce)),
                )
            }
            ("sr", None, None) if config.annotations.is_some() => {
                crate::study_results::result(&request.body, identity, kind, None)
            }
            ("seg", None, None) if config.ai.is_some() => {
                crate::study_results::result(&request.body, identity, kind, None)
            }
            _ => None,
        }
    };
    run().map_or_else(
        || {
            text_reply(
                422,
                Some("study-result"),
                "The result format or its image reference is unsupported.",
            )
        },
        |value| dicweb_json_reply(&value),
    )
}

fn get_reply(viewer: &Viewer, request: &Request) -> Reply {
    if request.path == "/held" {
        return held_reply(viewer);
    }
    if request.path == "/" || request.path == "/index.html" {
        return page_reply();
    }
    if request.path == "/more" || request.path == "/more.html" {
        return html_page(HtmlPage::More);
    }
    if request.path == "/use" || request.path == "/use.html" {
        return html_page(HtmlPage::Use);
    }
    if request.path == "/synthetic" {
        let body = format!("{{\"slices\":{SLICES}}}");
        return bare(200, "application/json", body.into_bytes());
    }
    if request.path == "/mark-documents.mjs" {
        return library_reply(&library_root(), &request.path, test_arming());
    }
    if request.path == "/annotation-correlation.js" {
        return worker_script_reply(include_str!("annotation-correlation.js"));
    }
    if request.path == "/study-sources.js" {
        return worker_script_reply(include_str!("study-sources.js"));
    }
    if request.path == "/slide-view.js" {
        return worker_script_reply(include_str!("slide-view.js"));
    }
    if request.path == "/render-worker.js" {
        return worker_script_reply(RENDER_WORKER);
    }
    if request.path == "/decode-worker.js" {
        return worker_script_reply(DECODE_WORKER);
    }
    if request.path == "/volume-worker.js" {
        return worker_script_reply(VOLUME_WORKER);
    }
    if request.path.starts_with("/lib/") {
        if request.path.starts_with("/lib/decode-trap-probe/")
            || request.path.starts_with("/lib/render-trap-probe/")
            || request.path.starts_with("/lib/volume-trap-probe/")
        {
            return trap_probe_reply(&library_root(), &request.path, test_arming());
        }
        return library_reply(&library_root(), &request.path, test_arming());
    }
    if let Some(rest) = request.path.strip_prefix("/synthetic/")
        && let Ok(index) = rest.parse::<u32>()
        && let Some(bytes) = slice(index)
    {
        return bare(200, "application/octet-stream", bytes);
    }
    text_reply(404, None, "not found")
}

/// `GET /render-worker.js`, `GET /decode-worker.js` and
/// `GET /volume-worker.js`.
///
/// The three fixed worker scripts, each the checked-in source itself through
/// its `include_str!` constant, with the worker policy attached to these
/// three responses and to no others.
fn worker_script_reply(source: &'static str) -> Reply {
    let mut reply = bare(
        200,
        "text/javascript; charset=utf-8",
        source.as_bytes().to_vec(),
    );
    reply.worker_policy = true;
    reply
}

/// The built `@ocelli/core` modules the page may load, by name.
///
/// The relative runtime closure of index, video.worker and video-folder-page,
/// without tests, which `library_files_match_the_runtime_roots_closure` reads
/// from the tracked sources. `import type` and `export type` edges emit no
/// import the browser follows, so they are not counted.
const LIBRARY_FILES: &[&str] = &[
    "alongside",
    "annotation",
    "annotation-state",
    "bulk",
    "capabilities",
    "commands",
    "conformance",
    "conformance.generated",
    "crop",
    "crosshair",
    "cursor",
    "dicomweb",
    "dicomweb-viewer",
    "document-codec",
    "errors",
    "events",
    "facts.generated",
    "fatal",
    "flag",
    "frame-cache",
    "frame-facts",
    "generated",
    "generated/document-wasm",
    "index",
    "instance-bytes",
    "intersection",
    "keys",
    "load",
    "magnify",
    "manipulation",
    "marks",
    "matrix",
    "measurement-persist",
    "migrate",
    "ocelli-error",
    "options",
    "orientation",
    "panic",
    "playbook",
    "pointer",
    "pool",
    "provenance",
    "release",
    "ring",
    "sculpt",
    "seam",
    "secondary-capture",
    "shadow",
    "snapshot",
    "sr",
    "stack-view",
    "stack-workers",
    "startup",
    "tid1500",
    "tid2010",
    "tools",
    "video",
    "video-dicomweb",
    "video-folder",
    "video-folder-page",
    "video-folder.worker",
    "video-outcome",
    "video-protocol",
    "video-query",
    "video.worker",
    "viewport",
    "waveform",
];

/// The repository root this crate was built in. `/lib/` reads under it at
/// request time, revalidated by each resolved file's length and
/// modification time, so the crate builds and its tests run without the
/// library build and a rebuild is served without a restart.
fn library_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The served library bytes, held per resolved file and shared.
///
/// The bound: an entry exists only for a resolved file path from
/// [`library_reply`]'s fixed match arms, which name the fixed module routes
/// and the names in [`LIBRARY_FILES`], or for the one fixed
/// [`MARK_DOCUMENTS`] route. A request path that resolves to none of
/// them is refused before any read and never enters the map, so the map
/// holds at most the bytes of that fixed set and never grows with traffic.
/// A file entry is replaced, never added to: a request whose
/// `std::fs::metadata` length or modification time differs from the
/// entry's re-reads the file and replaces the bytes, so a rebuild while the
/// viewer runs is served fresh. A file whose read fails is not cached, so
/// a missing build keeps answering its error until the build exists. A
/// metadata error falls back to the old uncached read for that request.
/// The static entry is the compiled-in script, pinned at compile time,
/// with no file behind it to revalidate.
type LibraryBytes = std::collections::HashMap<std::path::PathBuf, LibraryEntry>;

/// One cached library payload, keyed by its resolved source.
///
/// A file entry carries the length and modification time
/// `std::fs::metadata` reported when its bytes were read, and a request
/// whose stat differs on either re-reads the file and replaces the entry.
/// The static entry is the compiled-in mark-documents script, which has no
/// file behind it and nothing to revalidate.
enum LibraryEntry {
    File {
        len: u64,
        modified: Option<std::time::SystemTime>,
        bytes: std::sync::Arc<[u8]>,
    },
    Static(std::sync::Arc<[u8]>),
}

/// What a request resolves to before any read: a file named by the fixed
/// match arms, or the compiled-in script. The request never names a file.
enum LibraryPayload {
    File(std::path::PathBuf),
    Static(&'static [u8]),
}

static LIBRARY_BYTES: std::sync::LazyLock<std::sync::Mutex<LibraryBytes>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

/// `GET /lib/ocelli-core/<name>.js` and `GET /mark-documents.mjs`.
///
/// The first serves `packages/core/dist/<name>.js` only when `<name>` is in
/// [`LIBRARY_FILES`], and the file read is named by the listed constant, not
/// by the request. The WASM package assets are also read by their
/// literal paths: the render module from `crates/ocelli-wasm/pkg`, the
/// decode module from `crates/ocelli-wasm/pkg-decode`, the checks module
/// from `crates/ocelli-wasm/pkg-checks`, the video module
/// from `crates/ocelli-wasm/pkg-video`, the volume module from
/// `crates/ocelli-wasm/pkg-volume`, and Compare's presentation module from
/// `crates/ocelli-wasm/pkg-presentation`, each as its `ocelli_wasm.js` glue and
/// `ocelli_wasm_bg.wasm` binary. The document module is embedded in Core
/// and has no served asset. Any other path
/// under `/lib/` is 404. A listed file that is not on disk is 404 with
/// `X-Ocelli-Error: library`, and a missing module build with
/// `X-Ocelli-Error: wasm`, which is how the page knows what is missing.
///
/// Each resolved file is held in [`LIBRARY_BYTES`] and served from those
/// shared bytes, re-read and its entry replaced when its length or
/// modification time changes, so a repeated page open neither re-reads nor
/// re-allocates an unchanged file and a rebuild is served fresh. Reply
/// bytes and headers are unchanged.
///
/// Armed, the three module routes the workers import serve the panic-probe
/// trap builds from the gitignored out-dirs instead, so a worker's own
/// instance is the probe build, and a missing build names the trap build
/// command. Unarmed, the served builds and every message are unchanged.
fn library_reply(root: &std::path::Path, path: &str, armed: bool) -> Reply {
    let read = |file: &std::path::Path| std::fs::read(file);
    library_reply_through(&LIBRARY_BYTES, root, path, armed, &read)
}

/// [`library_reply`] with the cache and the read named, so a test can count
/// the file reads the cache absorbs through this seam and hold its own
/// bounded map.
fn library_reply_through(
    cache: &std::sync::Mutex<LibraryBytes>,
    root: &std::path::Path,
    path: &str,
    armed: bool,
    read: &dyn Fn(&std::path::Path) -> std::io::Result<Vec<u8>>,
) -> Reply {
    // Armed, the three module routes the workers already import read the
    // panic-probe builds out of the gitignored out-dirs, and a missing
    // build names the trap build command. Unarmed, the directories, bytes
    // and messages are the production ones.
    let (render_dir, decode_dir, volume_dir, render_missing, decode_missing, volume_missing) =
        if armed {
            (
                "crates/ocelli-wasm/target/render-trap-probe",
                "crates/ocelli-wasm/target/decode-trap-probe",
                "crates/ocelli-wasm/target/volume-trap-probe",
                "the render module build is not on disk. Build it with: wasm-pack build crates/ocelli-wasm --target web --out-dir target/render-trap-probe -- --features panic-probe",
                "the decode module build is not on disk. Build it with: wasm-pack build crates/ocelli-wasm --target web --out-dir target/decode-trap-probe -- --no-default-features --features decode-worker,panic-probe",
                "the volume module build is not on disk. Build it with: wasm-pack build crates/ocelli-wasm --target web --out-dir target/volume-trap-probe -- --no-default-features --features volume-worker,panic-probe",
            )
        } else {
            (
                "crates/ocelli-wasm/pkg",
                "crates/ocelli-wasm/pkg-decode",
                "crates/ocelli-wasm/pkg-volume",
                "the render module build is not on disk. Run bin/ocelli.sh wasm in the repository",
                "the decode module build is not on disk. Run bin/ocelli.sh wasm-decode in the repository",
                "the volume module build is not on disk. Run bin/ocelli.sh wasm-volume in the repository",
            )
        };
    let (payload, content_type, code, missing) = match path {
        "/lib/ocelli-wasm/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join(render_dir).join("ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "wasm",
            render_missing,
        ),
        "/lib/ocelli-wasm/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(
                root.join(render_dir).join("ocelli_wasm_bg.wasm"),
            )),
            "application/wasm",
            "wasm",
            render_missing,
        ),
        "/lib/ocelli-wasm-decode/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join(decode_dir).join("ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "wasm",
            decode_missing,
        ),
        "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(
                root.join(decode_dir).join("ocelli_wasm_bg.wasm"),
            )),
            "application/wasm",
            "wasm",
            decode_missing,
        ),
        "/lib/ocelli-wasm-checks/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-checks/ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "wasm",
            "the checks module build is not on disk. Run bin/ocelli.sh wasm-checks in the repository",
        ),
        "/lib/ocelli-wasm-checks/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-checks/ocelli_wasm_bg.wasm"),
            )),
            "application/wasm",
            "wasm",
            "the checks module build is not on disk. Run bin/ocelli.sh wasm-checks in the repository",
        ),
        "/lib/ocelli-wasm-waveform/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-waveform/ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "wasm",
            "the waveform module build is not on disk. Run bin/ocelli.sh wasm-waveform in the repository",
        ),
        "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-waveform/ocelli_wasm_bg.wasm"),
            )),
            "application/wasm",
            "wasm",
            "the waveform module build is not on disk. Run bin/ocelli.sh wasm-waveform in the repository",
        ),
        "/lib/ocelli-presentation/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-presentation/ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "wasm",
            "the presentation module is not on disk. Run bin/ocelli.sh wasm-presentation in the repository",
        ),
        "/lib/ocelli-presentation/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(root.join(
                "crates/ocelli-wasm/pkg-presentation/ocelli_wasm_bg.wasm",
            ))),
            "application/wasm",
            "wasm",
            "the presentation module is not on disk. Run bin/ocelli.sh wasm-presentation in the repository",
        ),
        "/lib/ocelli-video/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-video/ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "library",
            "the video module build is not on disk. Run bin/ocelli.sh wasm-video in the repository",
        ),
        "/lib/ocelli-video/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(
                root.join("crates/ocelli-wasm/pkg-video/ocelli_wasm_bg.wasm"),
            )),
            "application/wasm",
            "library",
            "the video module build is not on disk. Run bin/ocelli.sh wasm-video in the repository",
        ),
        "/lib/ocelli-volume/ocelli_wasm.js" => (
            Some(LibraryPayload::File(
                root.join(volume_dir).join("ocelli_wasm.js"),
            )),
            "text/javascript; charset=utf-8",
            "wasm",
            volume_missing,
        ),
        "/lib/ocelli-volume/ocelli_wasm_bg.wasm" => (
            Some(LibraryPayload::File(
                root.join(volume_dir).join("ocelli_wasm_bg.wasm"),
            )),
            "application/wasm",
            "wasm",
            volume_missing,
        ),
        "/lib/viewer-theme.js" => (
            Some(LibraryPayload::Static(include_bytes!("viewer-theme.js"))),
            "text/javascript; charset=utf-8",
            "library",
            "the static theme script has no file to miss",
        ),
        "/lib/viewer-theme.css" => (
            Some(LibraryPayload::Static(include_bytes!("viewer-theme.css"))),
            "text/css; charset=utf-8",
            "library",
            "the static theme style has no file to miss",
        ),
        "/lib/viewer-select.js" => (
            Some(LibraryPayload::File(
                root.join("examples/folder-viewer/dist/viewer-select.js"),
            )),
            "text/javascript; charset=utf-8",
            "library",
            "the viewer controls are not built. Run npm run build -w @ocelli/folder-viewer in the repository",
        ),
        "/lib/rendered-capture.js" => (
            Some(LibraryPayload::File(
                root.join("examples/folder-viewer/dist/rendered-capture.js"),
            )),
            "text/javascript; charset=utf-8",
            "library",
            "rendered capture is not built. Run npm run build -w @ocelli/folder-viewer in the repository",
        ),
        "/lib/display-window.js" => (
            Some(LibraryPayload::File(
                root.join("examples/folder-viewer/dist/display-window.js"),
            )),
            "text/javascript; charset=utf-8",
            "library",
            "display placement is not built. Run npm run build -w @ocelli/folder-viewer",
        ),
        "/lib/gpu-inference.js" => (
            Some(LibraryPayload::File(
                root.join("examples/folder-viewer/dist/gpu-inference.js"),
            )),
            "text/javascript; charset=utf-8",
            "library",
            "GPU inference is not built. Run npm run build -w @ocelli/folder-viewer",
        ),
        "/lib/onnxruntime-web/ort.webgpu.min.mjs"
        | "/lib/onnxruntime-web/ort-wasm-simd-threaded.asyncify.mjs"
        | "/lib/onnxruntime-web/ort-wasm-simd-threaded.asyncify.wasm"
        | "/lib/onnxruntime-web/LICENSE" => {
            let name = path.rsplit_once('/').map_or("", |(_, name)| name);
            let content_type = match name {
                "ort-wasm-simd-threaded.asyncify.wasm" => "application/wasm",
                "LICENSE" => "text/plain; charset=utf-8",
                _ => "text/javascript; charset=utf-8",
            };
            (
                Some(LibraryPayload::File(
                    root.join("examples/folder-viewer/dist/onnxruntime-web")
                        .join(name),
                )),
                content_type,
                "library",
                "ONNX Runtime Web is not built. Run npm run build -w @ocelli/folder-viewer",
            )
        }
        // The compiled-in marks script, served from the same shared cache
        // as the `/lib/` files instead of copied per request. There is no
        // file behind the static entry, so the error code and message are
        // never read.
        "/mark-documents.mjs" => (
            Some(LibraryPayload::Static(MARK_DOCUMENTS.as_bytes())),
            "text/javascript; charset=utf-8",
            "library",
            "the static script has no file to miss",
        ),
        _ => (
            path.strip_prefix("/lib/ocelli-core/")
                .and_then(|rest| rest.strip_suffix(".js"))
                .and_then(|asked| LIBRARY_FILES.iter().find(|name| **name == asked))
                .map(|name| {
                    LibraryPayload::File(root.join("packages/core/dist").join(format!("{name}.js")))
                }),
            "text/javascript; charset=utf-8",
            "library",
            "the library build is not on disk. Run npm run build -w @ocelli/core in the repository",
        ),
    };
    let Some(payload) = payload else {
        return text_reply(404, None, "not found");
    };
    // The bounded cache: one entry per resolved served file, never a
    // request path, replaced and never added to. A failed read is not
    // cached, so a missing build keeps answering its error, and the lock is
    // held across the read so concurrent first requests share one read
    // instead of racing two.
    let bytes = match payload {
        // The static script is pinned at compile time, so its entry
        // needs no stat and no read, keyed by the one fixed route.
        LibraryPayload::Static(static_bytes) => {
            let mut held = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match held.get(std::path::Path::new(path)) {
                Some(LibraryEntry::Static(bytes)) => std::sync::Arc::clone(bytes),
                _ => {
                    let bytes: std::sync::Arc<[u8]> = std::sync::Arc::from(static_bytes);
                    held.insert(
                        std::path::PathBuf::from(path),
                        LibraryEntry::Static(std::sync::Arc::clone(&bytes)),
                    );
                    bytes
                }
            }
        }
        LibraryPayload::File(file) => {
            // The stat is taken before the cache lock, so a hit holds the
            // lock only for the map lookup and compare. A rebuild landing
            // between the stat and the read stores the new bytes under the
            // old stat, which the next request's stat corrects with one
            // extra read.
            let stat = std::fs::metadata(&file);
            let mut held = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            match stat {
                // Revalidation: one stat per request allocates nothing, and
                // a length or modification time that differs from the
                // entry's re-reads the file and replaces the entry, so a
                // rebuild while the viewer runs is served fresh.
                Ok(meta) => {
                    let modified = meta.modified().ok();
                    let mut cached = None;
                    if let Some(LibraryEntry::File {
                        len,
                        modified: held_modified,
                        bytes,
                    }) = held.get(&file)
                        && *len == meta.len()
                        && *held_modified == modified
                    {
                        cached = Some(std::sync::Arc::clone(bytes));
                    }
                    match cached {
                        Some(bytes) => bytes,
                        None => match read(&file) {
                            Ok(bytes) => {
                                let bytes: std::sync::Arc<[u8]> = std::sync::Arc::from(bytes);
                                held.insert(
                                    file.clone(),
                                    LibraryEntry::File {
                                        len: meta.len(),
                                        modified,
                                        bytes: std::sync::Arc::clone(&bytes),
                                    },
                                );
                                bytes
                            }
                            Err(_) => return text_reply(404, Some(code), missing),
                        },
                    }
                }
                // A metadata error falls back to the old uncached read for
                // this request, served and not stored.
                Err(_) => match read(&file) {
                    Ok(bytes) => std::sync::Arc::from(bytes),
                    Err(_) => return text_reply(404, Some(code), missing),
                },
            }
        }
    };
    shared(200, content_type, bytes)
}

fn held_reply(viewer: &Viewer) -> Reply {
    let memory = viewer.memory_census();
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    let body = format!(
        "{{\"build\":\"{build}\",\"budget\":{budget},\"used\":{used},\"files\":{files},\"frames\":{frames},\"inflight\":{inflight},\"workspace\":{workspace},\"free\":{free},\"grey\":{grey},\"grey_replies\":{grey_replies},\"kept\":{kept}}}",
        budget = memory.pressure.budget,
        used = memory.pressure.used,
        files = memory.files,
        frames = memory.frames,
        inflight = memory.inflight,
        workspace = memory.workspace,
        free = memory.free,
        grey = memory.grey,
        grey_replies = memory.grey_replies,
        kept = memory.kept,
    );
    bare(200, "application/json", body.into_bytes())
}

fn page_reply() -> Reply {
    html_page(HtmlPage::Image)
}

/// The test-only arming switch, the environment variable `OCELLI_TEST_ARMING`,
/// read once at startup into a lazy static and off by default.
///
/// When it is unset nothing test-only is served or armed: the page is served
/// byte-identical to its literal, the page's query flags are inert on every
/// code path, and the two trap routes answer 404 with
/// `X-Ocelli-Error: test-arming`. Only the exact value `1` arms, through
/// [`arming_from_env`]: `0`, the empty string and any other text stay
/// unarmed, because a security toggle must fail closed. When it is set to
/// `1`, the served viewer page carries the arming bootstrap, the two module
/// routes the workers import serve the panic-probe trap builds, and the two
/// trap routes serve those builds directly for the browser cases to assert.
fn test_arming() -> bool {
    static ARMING: OnceLock<bool> = OnceLock::new();
    *ARMING.get_or_init(|| arming_from_env(std::env::var_os("OCELLI_TEST_ARMING").as_deref()))
}

/// The pure form of [`test_arming`]'s decision, so the exact-match rule is
/// testable without the process environment. Only the exact value `1` arms:
/// `0`, the empty string, any other text and unset all stay unarmed, because
/// an operator who writes `OCELLI_TEST_ARMING=0` to be explicit must get a
/// server that serves nothing test-only.
fn arming_from_env(value: Option<&std::ffi::OsStr>) -> bool {
    value == Some(std::ffi::OsStr::new("1"))
}

/// The page text one response serves.
///
/// Armed, the viewer page carries the bootstrap line ahead of its own
/// scripts, and every policy for it is computed over the same text, so the
/// inline hashes cover the bootstrap. Unarmed, the page constant itself,
/// byte for byte. The More and Use pages carry no flags and are never armed.
fn served_page_source(page: HtmlPage) -> &'static str {
    served_page_source_arming(page, test_arming())
}

/// The pure form of [`served_page_source`], so the armed text is testable
/// without the process environment.
fn served_page_source_arming(page: HtmlPage, armed: bool) -> &'static str {
    match page {
        HtmlPage::Image if armed => armed_page_text(),
        _ => page.source(),
    }
}

/// The armed viewer page text, leaked once per process so the page policy
/// cache can key on it. A page literal without the head marker serves
/// unarmed, which keeps this total without a panic.
fn armed_page_text() -> &'static str {
    static ARMED: OnceLock<&'static str> = OnceLock::new();
    ARMED.get_or_init(|| match PAGE.find(ARMING_HEAD) {
        Some(at) => {
            let mut text = String::with_capacity(PAGE.len() + ARMING_BOOTSTRAP.len());
            text.push_str(&PAGE[..at + ARMING_HEAD.len()]);
            text.push_str(ARMING_BOOTSTRAP);
            text.push_str(&PAGE[at + ARMING_HEAD.len()..]);
            Box::leak(text.into_boxed_str())
        }
        None => PAGE,
    })
}

fn html_page(page: HtmlPage) -> Reply {
    let mut reply = bare(
        200,
        "text/html; charset=utf-8",
        served_page_source(page).as_bytes().to_vec(),
    );
    reply.html_page = Some(page);
    reply
}

/// `GET /lib/decode-trap-probe/...`, `GET /lib/render-trap-probe/...` and
/// `GET /lib/volume-trap-probe/...`, the three trap-build routes.
///
/// Armed, they serve the panic-probe builds by their literal paths from the
/// gitignored out-dirs, with the glue and binary content types, and a
/// missing build answers 404 with `X-Ocelli-Error: wasm` naming its build
/// command, the way `scripts/panic_probe.mjs` reports a missing probe
/// module. Unarmed, they answer 404 with `X-Ocelli-Error: test-arming`, so
/// nothing test-only is served and nothing arms. Any other path is 404.
fn trap_probe_reply(root: &std::path::Path, path: &str, armed: bool) -> Reply {
    if !armed {
        return text_reply(
            404,
            Some("test-arming"),
            "the trap routes serve nothing without OCELLI_TEST_ARMING",
        );
    }
    let decode = "wasm-pack build crates/ocelli-wasm --target web --out-dir target/decode-trap-probe -- --no-default-features --features decode-worker,panic-probe";
    let render = "wasm-pack build crates/ocelli-wasm --target web --out-dir target/render-trap-probe -- --features panic-probe";
    let volume = "wasm-pack build crates/ocelli-wasm --target web --out-dir target/volume-trap-probe -- --no-default-features --features volume-worker,panic-probe";
    let (file, content_type, command) = match path {
        "/lib/decode-trap-probe/ocelli_wasm.js" => (
            root.join("crates/ocelli-wasm/target/decode-trap-probe/ocelli_wasm.js"),
            "text/javascript; charset=utf-8",
            decode,
        ),
        "/lib/decode-trap-probe/ocelli_wasm_bg.wasm" => (
            root.join("crates/ocelli-wasm/target/decode-trap-probe/ocelli_wasm_bg.wasm"),
            "application/wasm",
            decode,
        ),
        "/lib/render-trap-probe/ocelli_wasm.js" => (
            root.join("crates/ocelli-wasm/target/render-trap-probe/ocelli_wasm.js"),
            "text/javascript; charset=utf-8",
            render,
        ),
        "/lib/render-trap-probe/ocelli_wasm_bg.wasm" => (
            root.join("crates/ocelli-wasm/target/render-trap-probe/ocelli_wasm_bg.wasm"),
            "application/wasm",
            render,
        ),
        "/lib/volume-trap-probe/ocelli_wasm.js" => (
            root.join("crates/ocelli-wasm/target/volume-trap-probe/ocelli_wasm.js"),
            "text/javascript; charset=utf-8",
            volume,
        ),
        "/lib/volume-trap-probe/ocelli_wasm_bg.wasm" => (
            root.join("crates/ocelli-wasm/target/volume-trap-probe/ocelli_wasm_bg.wasm"),
            "application/wasm",
            volume,
        ),
        _ => return text_reply(404, None, "not found"),
    };
    match std::fs::read(file) {
        Ok(bytes) => bare(200, content_type, bytes),
        Err(_) => text_reply(
            404,
            Some("wasm"),
            &format!("the trap probe build is not on disk. Build it with: {command}"),
        ),
    }
}

/// A waveform uses the same body home and native decode schedule as preview.
/// Its WFM1 output retains its own charge until the Reply is delivered or drops.
fn waveform_route(
    viewer: &Viewer,
    request: Request,
    stream: Option<&TcpStream>,
    charge: &mut BodyCharge<'_>,
) -> Reply {
    if request.file_id.is_some() && !request.body.is_empty() {
        retire_request_body(charge, request.body);
        return text_reply(
            400,
            Some("header"),
            "a file id and a body cannot be sent together",
        );
    }
    if let Some(id) = request.file_id {
        return waveform_held(viewer, id, stream);
    }
    let body = request.body;
    if !viewer.schedules() {
        let result = crate::waveform::prepare(&body, viewer.inflight_counter());
        retire_request_body(charge, body);
        return waveform_reply(result, "body");
    }
    let home = charge.slot.as_ref().map(BodyPermit::worker);
    let mut live = || stream.is_none_or(peer_open);
    let Some(permit) = viewer.acquire_decode(home, &mut live) else {
        retire_request_body(charge, body);
        return busy_reply();
    };
    let body = BodyHome {
        body: Some(body),
        retire: charge.slot.as_ref().map(BodyPermit::retire),
    };
    let inflight = viewer.inflight_counter();
    let Some(result) = permit.call(move || crate::waveform::prepare(body.as_slice(), inflight))
    else {
        return busy_reply();
    };
    waveform_reply(result, "body")
}

fn waveform_held(viewer: &Viewer, id: FileId, stream: Option<&TcpStream>) -> Reply {
    // Keep one ordered owner through permit cancellation, worker dispatch
    // and execution. The reader retires before its charge on every path.
    let source = match viewer.charged_metadata_reader(id) {
        Ok(Some(source)) => source,
        Ok(None) => return gone(),
        Err(_) => return busy_reply(),
    };
    if !viewer.schedules() {
        let result = crate::waveform::prepare(source.0.bytes(), viewer.inflight_counter());
        drop(source);
        return waveform_reply(result, "held");
    }
    let mut live = || stream.is_none_or(peer_open);
    let Some(permit) = viewer.acquire_decode(None, &mut live) else {
        return busy_reply();
    };
    let inflight = viewer.inflight_counter();
    let Some(result) = permit.call(move || {
        let result = crate::waveform::prepare(source.0.bytes(), inflight);
        drop(source);
        result
    }) else {
        return busy_reply();
    };
    waveform_reply(result, "held")
}

fn waveform_reply(
    result: Result<crate::waveform::WaveformRecord, ocelli_dicom::WaveformError>,
    source: &'static str,
) -> Reply {
    match result {
        Ok(record) => {
            let mut reply = bare(200, "application/octet-stream", record.bytes);
            reply.owner = Some(Box::new(ReplyOwner::Body {
                _charge: record.charge,
            }));
            reply.source = Some(source);
            reply
        }
        Err(error) => text_reply(400, Some(error.code()), &error.to_string()),
    }
}

fn seg_edit_refusal(error: crate::seg_edit::EditError) -> Reply {
    let (status, token) = error.disposition();
    text_reply(status, Some(token), &error.to_string())
}

fn seg_edit_action(viewer: &Viewer, request: &Request, stream: Option<&TcpStream>) -> Reply {
    use crate::seg_edit::EditError;
    let Some(page) = request.page else {
        return seg_edit_refusal(EditError::Request);
    };
    if request.file_id.is_some() || request.body.len() > crate::seg_edit::REQUEST_MAX {
        return seg_edit_refusal(EditError::Request);
    }
    // Compare the resolved units across all scalar planes in this edit.
    let mut unit = [0; crate::value::UNIT_MAX_BYTES];
    let mut unit_len = None;
    match viewer
        .seg_edits()
        .edit(viewer, page, &request.body, |source, budget| {
            let held = match viewer.preview_source(source.file, source.frame) {
                PreviewSource::Gone => return Err(EditError::Stale),
                PreviewSource::VideoRequired => return Err(EditError::Mode),
                PreviewSource::Hit(held) => held,
                PreviewSource::Shared(bytes) => {
                    decode_for_value(viewer, source.file, source.frame, bytes, stream)
                        .map_err(|_| EditError::Modality)?
                        .ok_or(EditError::Mode)?
                }
            };
            let facts = held.value.as_ref().map_err(|_| EditError::Modality)?;
            let units = facts.unit().as_bytes();
            if units.is_empty() || facts.unit() == "unspecified" {
                return Err(EditError::Modality);
            }
            if let Some(len) = unit_len {
                if unit.get(..len) != Some(units) {
                    return Err(EditError::Modality);
                }
            } else {
                unit.get_mut(..units.len())
                    .ok_or(EditError::Modality)?
                    .copy_from_slice(units);
                unit_len = Some(units.len());
            }
            let length = usize::try_from(u64::from(held.width) * u64::from(held.height))
                .map_err(|_| EditError::Budget)?;
            let mut values = budget.vec(length)?;
            let mut eligible = budget.vec(length)?;
            for row in 0..held.height {
                for column in 0..held.width {
                    let stored = crate::value::stored_at(&held, column, row)
                        .map_err(|_| EditError::Modality)?;
                    let padded = if let Some(padding) = facts.padding() {
                        padding.contains(
                            crate::value::stored_integer(stored)
                                .map_err(|_| EditError::Modality)?,
                        )
                    } else {
                        false
                    };
                    eligible.push(!padded);
                    values.push(if padded {
                        0.0
                    } else {
                        f64::from(facts.modality.apply(stored).0)
                    });
                }
            }
            Ok(crate::seg_edit::ThresholdInput { values, eligible })
        }) {
        Ok(bytes) => bare(200, "application/json", bytes),
        Err(error) => seg_edit_refusal(error),
    }
}

fn seg_edit_export(viewer: &Viewer, request: &Request) -> Reply {
    use crate::seg_edit::EditError;
    let Some(page) = request.page else {
        return seg_edit_refusal(EditError::Request);
    };
    if request.file_id.is_some() || request.body.len() > crate::seg_edit::REQUEST_MAX {
        return seg_edit_refusal(EditError::Request);
    }
    match viewer.seg_edits().export(viewer, page, &request.body) {
        Ok(snapshot) => {
            let mut reply = if snapshot.missing_colour {
                text_reply(
                    400,
                    Some("seg-export-missing-colour"),
                    "seg-export-missing-colour",
                )
            } else {
                bare(200, "application/dicom", snapshot.bytes)
            };
            reply.owner = Some(Box::new(ReplyOwner::SegExport {
                skipped: snapshot.skipped,
                mapping: snapshot.mapping,
                _reservation: snapshot.reservation,
                _inflight: snapshot.inflight,
            }));
            reply
        }
        Err(error) => seg_edit_refusal(error),
    }
}

fn acquired_seg_action(viewer: &Viewer, request: &Request) -> Reply {
    let Some(page) = request.page else {
        return acquired_seg_refusal(NativeSegError::Request);
    };
    if request.file_id.is_some() || request.body.len() > segmentation::ACTION_MAX {
        return acquired_seg_refusal(NativeSegError::Request);
    }
    match viewer.acquired_seg().act(viewer, page, &request.body) {
        Ok(revision) => bare(
            200,
            "application/json",
            format!(r#"{{"revision":"{revision}"}}"#).into_bytes(),
        ),
        Err(error) => acquired_seg_refusal(error),
    }
}

fn acquired_seg_refusal(error: NativeSegError) -> Reply {
    let (status, token) = match error {
        NativeSegError::Gone => (410, "seg-gone"),
        NativeSegError::Stale => (409, "seg-stale"),
        NativeSegError::Owner => (409, "seg-owner"),
        NativeSegError::Budget | NativeSegError::Allocation => (413, "seg-budget"),
        NativeSegError::Colour => (400, "seg-colour"),
        NativeSegError::Target => (400, "seg-target"),
        NativeSegError::Surface => (400, "seg-surface"),
        NativeSegError::Contour => (400, "seg-contour"),
        NativeSegError::Import(ocelli_dicom::BinarySegError::Fractional) => (400, "seg-fractional"),
        NativeSegError::Import(ocelli_dicom::BinarySegError::Labelmap) => (400, "seg-labelmap"),
        NativeSegError::Import(
            ocelli_dicom::BinarySegError::Budget | ocelli_dicom::BinarySegError::Allocation,
        )
        | NativeSegError::Registration(
            ocelli_dicom::BinarySegRegistrationError::Budget
            | ocelli_dicom::BinarySegRegistrationError::Allocation,
        ) => (413, "seg-budget"),
        NativeSegError::Registration(_) | NativeSegError::SourceIdentity => (400, "seg-source"),
        _ => (400, "seg-request"),
    };
    text_reply(status, Some(token), &error.to_string())
}

fn preview_acquired_seg(
    viewer: &Viewer,
    request: &Request,
    stream: Option<&TcpStream>,
) -> (Reply, Option<GreyHome>) {
    let (Some(file), Some(page), Some(Ok(revision))) =
        (request.file_id, request.page, request.display.acquired_seg)
    else {
        return (acquired_seg_refusal(NativeSegError::Request), None);
    };
    let headers = &request.display;
    if headers.mode.is_some()
        || headers.width.is_some()
        || headers.height.is_some()
        || headers.unusable
    {
        return (acquired_seg_refusal(NativeSegError::Target), None);
    }
    let source = AcquiredSegFrame {
        file,
        frame: request.frame.frame,
    };
    if let Err(error) = viewer.acquired_seg().verify(viewer, page, revision, source) {
        return (acquired_seg_refusal(error), None);
    }
    let (mut reply, home) = preview_held(viewer, file, request.frame, headers, stream);
    let Some(grey) = reply.grey.as_mut() else {
        return (reply, home);
    };
    // The ordinary renderer has already applied its F-247 mask.
    let outcome = viewer.acquired_seg().draw(
        viewer,
        page,
        revision,
        source,
        BasePreview {
            width: grey.width,
            height: grey.height,
            channels: grey.channels,
            bytes: &reply.body,
        },
    );
    match outcome {
        Ok(Some(drawn)) => {
            let previous = std::mem::replace(&mut reply.body, drawn.bytes);
            restore_acquired_base(viewer, home, previous);
            grey.channels = 3;
            reply.owner = Some(Box::new(ReplyOwner::Segmentation {
                _reservation: drawn.reservation,
                _inflight: drawn.inflight,
            }));
            (reply, None)
        }
        Ok(None) => (reply, home),
        Err(error) => {
            restore_acquired_base(viewer, home, reply.body);
            (acquired_seg_refusal(error), None)
        }
    }
}

fn preview_seg_edit(
    viewer: &Viewer,
    request: &Request,
    stream: Option<&TcpStream>,
) -> (Reply, Option<GreyHome>) {
    use crate::seg_edit::EditError;
    let (Some(file), Some(page), Some(Ok(revision))) =
        (request.file_id, request.page, request.display.seg_edit)
    else {
        return (seg_edit_refusal(EditError::Request), None);
    };
    let headers = &request.display;
    if headers.mode.is_some()
        || headers.width.is_some()
        || headers.height.is_some()
        || headers.acquired_seg.is_some()
        || headers.unusable
    {
        return (seg_edit_refusal(EditError::Mode), None);
    }
    let source = AcquiredSegFrame {
        file,
        frame: request.frame.frame,
    };
    let (mut reply, home) = preview_held(viewer, file, request.frame, headers, stream);
    let Some(grey) = reply.grey.as_mut() else {
        return (reply, home);
    };
    match viewer.seg_edits().draw(
        viewer,
        page,
        revision,
        source,
        BasePreview {
            width: grey.width,
            height: grey.height,
            channels: grey.channels,
            bytes: &reply.body,
        },
    ) {
        Ok(Some(drawn)) => {
            let previous = std::mem::replace(&mut reply.body, drawn.bytes);
            restore_acquired_base(viewer, home, previous);
            grey.channels = 3;
            reply.owner = Some(Box::new(ReplyOwner::Segmentation {
                _reservation: drawn.reservation,
                _inflight: drawn.inflight,
            }));
            (reply, None)
        }
        Ok(None) => (reply, home),
        Err(error) => {
            restore_acquired_base(viewer, home, reply.body);
            (seg_edit_refusal(error), None)
        }
    }
}

fn restore_acquired_base(viewer: &Viewer, home: Option<GreyHome>, bytes: Vec<u8>) {
    if let Some(home) = home {
        home.restore_grey(bytes);
    } else {
        viewer.recycle_grey(bytes);
    }
}

fn preview_route(
    viewer: &Viewer,
    request: Request,
    stream: Option<&TcpStream>,
    charge: &mut BodyCharge<'_>,
) -> (Reply, Option<GreyHome>) {
    if request.file_id.is_some() && !request.body.is_empty() {
        retire_request_body(charge, request.body);
        return (
            text_reply(
                400,
                Some("header"),
                "a file id and a body cannot be sent together",
            ),
            None,
        );
    }
    if request.display.seg_edit.is_some() {
        let result = preview_seg_edit(viewer, &request, stream);
        retire_request_body(charge, request.body);
        return result;
    }
    if request.display.acquired_seg.is_some() {
        let result = preview_acquired_seg(viewer, &request, stream);
        retire_request_body(charge, request.body);
        return result;
    }
    if let Some(id) = request.file_id {
        return preview_held(viewer, id, request.frame, &request.display, stream);
    }
    let body = request.body;
    if !viewer.schedules() {
        // The direct path decodes on the caller, which is the thread that
        // allocated the body here. The frame checks run before the display
        // headers resolve, the same order the held route keeps.
        if let Err(error) = validate_frame_request(request.frame) {
            retire_request_body(charge, body);
            return (error_reply(error), None);
        }
        let display = match display_request_from(&request.display) {
            Ok(display) => display,
            Err(reply) => {
                retire_request_body(charge, body);
                return (reply, None);
            }
        };
        let mut reply = match display {
            Some(display) => from_display_preview(preview_display_frame_with_status(
                &body,
                request.frame,
                display,
            )),
            None => match preview_frame_with_status(&body, request.frame) {
                Ok(preview) => from_preview_with_source(Ok(preview), None),
                Err(refusal) => preview_decode_reply(refusal),
            },
        };
        if reply.status == 200 {
            reply.source = Some("body");
        }
        retire_request_body(charge, body);
        return (reply, None);
    }
    // The scheduled server decodes every preview on a decode worker, the
    // body form included. No connection thread decodes.
    if let Err(error) = validate_frame_request(request.frame) {
        retire_request_body(charge, body);
        return (error_reply(error), None);
    }
    // The display headers resolve after the frame and window checks above,
    // F-246.
    let display = match display_request_from(&request.display) {
        Ok(display) => display,
        Err(reply) => {
            retire_request_body(charge, body);
            return (reply, None);
        }
    };
    let home = charge.slot.as_ref().map(BodyPermit::worker);
    let mut live = || stream.is_none_or(peer_open);
    let Some(permit) = viewer.acquire_decode(home, &mut live) else {
        retire_request_body(charge, body);
        return (busy_reply(), None);
    };
    let body_retire = charge.slot.as_ref().map(BodyPermit::retire);
    let inflight = viewer.inflight_counter();
    let gate = viewer.grey_gate();
    let cache = viewer.cache_handle();
    let frame = request.frame;
    let body = BodyHome {
        body: Some(body),
        retire: body_retire,
    };
    let job_gate = Arc::clone(&gate);
    let job_cache = cache.clone();
    let job_inflight = Arc::clone(&inflight);
    let Some(outcome) = permit.call(move || {
        pooled_body_preview(body, frame, display, &job_inflight, &job_gate, &job_cache)
    }) else {
        return (busy_reply(), None);
    };
    let work = match outcome {
        PooledOutcome::Ready(work) => work,
        PooledOutcome::ReconstructionBusy => return (reconstruction_busy_reply(), None),
        PooledOutcome::Congested(congested) => {
            debug_assert_eq!(congested.place.grey_len(), congested.grey_len());
            let place = congested.place;
            let sample_charge = congested.sample_charge;
            // The samples stay charged as in flight until they are recycled,
            // on every path out of this branch.
            let settle = |samples: Option<Vec<u8>>| {
                if let Some(samples) = samples {
                    cache.recycle_sample_buffer(samples);
                }
                if sample_charge > 0 {
                    Viewer::release_counter(&inflight, sample_charge);
                }
            };
            let RenderInput::Decoded(held) = congested.input else {
                // The body form only defers a frame it decoded.
                drop(place);
                settle(None);
                return (grey_busy_reply(), None);
            };
            // The decode slot is free while the reply waits for the cap. The
            // body slot is kept, so at most four body-form previews wait with
            // their samples.
            drop(permit);
            let Some(claim) = wait_for_grey(&gate, place, stream) else {
                settle(held.into_packed_samples());
                return (grey_busy_reply(), None);
            };
            // From here an early return drops `claim`, which releases it.
            let Some(permit) = viewer.acquire_decode(None, &mut live) else {
                settle(held.into_packed_samples());
                return (busy_reply(), None);
            };
            let job_gate = Arc::clone(&gate);
            let source = display.is_some().then_some([held.width, held.height]);
            let Some((rendered, held, phase)) =
                permit.call(move || render_decoded(held, request.frame, display, &job_gate, claim))
            else {
                // The job did not run. The closure, the claim and the frame
                // inside it were dropped with it.
                settle(None);
                return (busy_reply(), None);
            };
            merge_worker_phases(phase);
            settle(held.into_packed_samples());
            let Capped::Rendered(done) = rendered else {
                // The claim already covered this grey, so the cap cannot
                // refuse it. Nothing is held either way.
                return (grey_busy_reply(), None);
            };
            let (preview, claim) = *done;
            return reply_with_home(
                from_preview_with_source(preview, source),
                "body",
                permit,
                claim,
            );
        }
    };
    merge_worker_phases(work.phase);
    reply_with_home(
        from_preview_with_source(work.preview, work.source),
        "body",
        permit,
        work.claim,
    )
}

/// A 200 reply keeps its claim with the worker's way home. Any other reply
/// holds no grey, so a claim left over is dropped and released.
fn reply_with_home(
    mut reply: Reply,
    source: &'static str,
    permit: crate::held::DecodePermit,
    claim: Option<GreyClaim>,
) -> (Reply, Option<GreyHome>) {
    if reply.status != 200 {
        return (reply, None);
    }
    reply.source = Some(source);
    match claim {
        // The grey is ready, so the permit ends with the decode. The slot is
        // free before the reply is written, and the grey goes back to its
        // worker by message after the write.
        Some(claim) => (reply, Some(permit.finish(claim))),
        None => (reply, None),
    }
}

/// A pooled request body inside a decode job.
///
/// The decode runs on whichever decode worker is free, and the body was
/// allocated by another worker. Drop sends the bytes back to that worker, so
/// the body is freed where it was allocated. A dead worker drops them here
/// instead, as [`retire_bytes`] does.
struct BodyHome {
    body: Option<Vec<u8>>,
    retire: Option<Sender<Vec<u8>>>,
}

impl BodyHome {
    fn as_slice(&self) -> &[u8] {
        self.body.as_deref().unwrap_or(&[])
    }
}

impl Drop for BodyHome {
    fn drop(&mut self) {
        if let Some(bytes) = self.body.take() {
            match &self.retire {
                Some(tx) => retire_bytes(tx, bytes),
                None => drop(bytes),
            }
        }
    }
}

/// Decode a body-form preview on a decode worker.
///
/// The sample bytes are charged as in flight until they are recycled. When
/// the render runs here that is before the job ends. When the grey cap
/// defers the render the job ends with the samples still charged, and the
/// caller recycles them and releases the charge after its wait, on every
/// path out of the wait. The decode takes a parked buffer of its length when
/// there is one, and allocates otherwise. It never evicts a cached entry and
/// never steals a cached frame, because no frame is stored. After the render
/// the buffer returns to the free list when cached bytes plus free bytes fit
/// the budget, and is freed otherwise.
fn pooled_body_preview(
    body: BodyHome,
    request: FrameRequest,
    display: Option<DisplayRequest>,
    inflight: &std::sync::atomic::AtomicUsize,
    gate: &Arc<GreyGate>,
    cache: &CacheHandle,
) -> PooledOutcome {
    let mut samples = Vec::new();
    let mut sample_charge = 0_usize;
    let decoded = with_decode_workspace(|workspace| {
        decode_held_with_status(
            body.as_slice(),
            request.frame,
            &mut workspace.native,
            &mut samples,
            &mut |capacity| {
                sample_charge = capacity;
                inflight.fetch_add(capacity, std::sync::atomic::Ordering::Relaxed);
            },
            &mut |len, _| cache.claim_parked_buffer(len),
        )
    });
    drop(body);
    match decoded {
        Ok(held) => {
            let (source_width, source_height) = (held.width, held.height);
            let (preview, claim) = match render_capped(&held, request, gate, None, display) {
                Capped::Rendered(done) => *done,
                Capped::Full(place) => {
                    return PooledOutcome::Congested(Box::new(CongestedWork {
                        input: RenderInput::Decoded(Box::new(held)),
                        sample_charge,
                        display,
                        place,
                    }));
                }
            };
            if let Some(buffer) = held.into_packed_samples() {
                samples = buffer;
            }
            if sample_charge > 0 {
                Viewer::release_counter(inflight, sample_charge);
            }
            cache.recycle_sample_buffer(samples);
            PooledOutcome::Ready(Box::new(PooledWork {
                gone: false,
                source: display.is_some().then_some([source_width, source_height]),
                preview,
                claim,
                fresh: false,
                phase: phases(),
                decoded: None,
            }))
        }
        Err(error) => {
            if sample_charge > 0 {
                Viewer::release_counter(inflight, sample_charge);
            }
            if error == PreviewDecodeRefusal::ReconstructionBusy {
                cache.recycle_sample_buffer(samples);
                return PooledOutcome::ReconstructionBusy;
            }
            PooledOutcome::Ready(Box::new(PooledWork {
                gone: false,
                preview: Err(error.into()),
                source: None,
                claim: None,
                fresh: false,
                phase: phases(),
                decoded: None,
            }))
        }
    }
}

fn busy_reply() -> Reply {
    text_reply(
        503,
        Some("busy"),
        "this process is already serving its connection limit",
    )
}

/// Discard the unread body of a refused request so close does not reset it.
///
/// [`close_refused`] calls this for every header-time refusal, the busy 503
/// included, after the reply is written and the write half is shut. This
/// reads into an 8 KiB stack array and drops every byte. It stops at the
/// declared length, at [`BUSY_DRAIN_CAP`], or after [`BUSY_DRAIN_WAIT`] with
/// no further bytes.
fn discard_busy_body(stream: &mut TcpStream, pending: &[u8], header_end: usize) {
    let declared = declared_length(pending, header_end);
    let already = pending.len().saturating_sub(header_end);
    let limit = declared.min(BUSY_DRAIN_CAP);
    let mut left = limit.saturating_sub(already.min(limit));
    if declared == 0 {
        left = BUSY_DRAIN_CAP.saturating_sub(already.min(BUSY_DRAIN_CAP));
    }
    let _ = stream.set_read_timeout(Some(BUSY_DRAIN_WAIT));
    let mut chunk = [0_u8; 8192];
    while left > 0 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => left = left.saturating_sub(n),
        }
    }
}

/// Close a connection refused from its headers without resetting it.
///
/// A refusal decided from the headers alone can leave the declared body in
/// the socket, and Linux answers a close over unread bytes with a reset that
/// a client may see in place of the reply it was sent. The write half is
/// shut first, so the client holds the whole reply and the end of stream
/// before any wait, and then the unread body is discarded. The busy 503 is
/// closed here too. A header that never ended declares nothing, so what
/// follows is read until the end of stream, [`BUSY_DRAIN_CAP`], or
/// [`BUSY_DRAIN_WAIT`] with no further bytes. Shutting the read half before
/// drop prevented the reset in the Mac refusal test.
fn close_refused(stream: &mut TcpStream, pending: &[u8]) {
    let _ = stream.flush();
    let _ = stream.shutdown(std::net::Shutdown::Write);
    match header_end_at(pending) {
        Some(end) if declared_length(pending, end) == 0 => {}
        Some(end) => discard_busy_body(stream, pending, end),
        None => discard_busy_body(stream, &[], 0),
    }
    let _ = stream.shutdown(std::net::Shutdown::Read);
}

fn declared_length(pending: &[u8], header_end: usize) -> usize {
    let Some(header) = pending.get(..header_end) else {
        return 0;
    };
    let Ok(text) = std::str::from_utf8(header) else {
        return 0;
    };
    for line in text.split("\r\n") {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.eq_ignore_ascii_case("content-length") {
            return value.trim().parse::<usize>().unwrap_or(0);
        }
    }
    0
}

fn peer_closed(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::BrokenPipe
            | std::io::ErrorKind::ConnectionAborted
    )
}

/// Whether a thread that does not yet hold a permit should keep waiting.
///
/// A reset, an abort, or a read of no bytes means the peer has gone. The
/// caller asks only while the permit pool is empty. A request that already
/// holds a permit is still answered, including after the client finished
/// its write.
fn peer_open(stream: &TcpStream) -> bool {
    if matches!(stream.take_error(), Ok(Some(error)) if peer_closed(&error)) {
        return false;
    }
    let timeout = stream.read_timeout().ok().flatten();
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let mut probe = [0_u8; 1];
    let open = match stream.peek(&mut probe) {
        Ok(0) => false,
        Err(error) if peer_closed(&error) => false,
        Ok(_) | Err(_) => true,
    };
    let _ = stream.set_nonblocking(false);
    if let Some(timeout) = timeout {
        let _ = stream.set_read_timeout(Some(timeout));
    }
    open
}

struct PooledWork {
    gone: bool,
    preview: Result<Preview, PreviewError>,
    /// The drawn frame's source extent for a display reply, F-246, written
    /// to `X-Ocelli-Source-Width` and `X-Ocelli-Source-Height`. `None` for
    /// every source-size reply.
    source: Option<[u32; 2]>,
    /// The grey reply's bytes under the cap. Only a rendered grey has one.
    claim: Option<GreyClaim>,
    fresh: bool,
    phase: crate::preview::PhaseRecord,
    decoded: Option<DecodedWork>,
}

struct DecodedWork {
    held: crate::preview::HeldFrame,
    sample_charge: usize,
}

/// A frame waiting to be rendered, held by the connection that owns the grey.
enum RenderInput {
    /// A cached frame. Its grey is `width * height` bytes.
    Hit(Arc<CachedFrame>),
    /// A decoded frame that no cache entry holds yet. Its sample bytes stay
    /// charged to inflight until the caller stores or recycles them.
    Decoded(Box<crate::preview::HeldFrame>),
}

impl RenderInput {
    fn grey_len(&self) -> usize {
        let (width, height, channels) = match self {
            Self::Hit(held) => (held.width, held.height, held.channels()),
            Self::Decoded(held) => (held.width, held.height, held.channels()),
        };
        grey_bytes(width, height, channels)
    }

    /// The grey length one request waits for: the display target's byte
    /// count when a display request drew, F-246, and the source grey's
    /// otherwise. The channels the display reply carries are the held
    /// frame's own, one monochrome byte or three colour bytes.
    fn grey_len_for(&self, display: Option<DisplayRequest>) -> usize {
        match display {
            None => self.grey_len(),
            Some(display) => {
                let channels = match self {
                    Self::Hit(held) => held.channels(),
                    Self::Decoded(held) => held.channels(),
                };
                grey_bytes(display.target[0], display.target[1], channels)
            }
        }
    }
}

/// What one decode worker job returned.
enum PooledOutcome {
    /// The decode refused before any frame could enter the cache.
    ReconstructionBusy,
    /// The grey cap admitted the render, or the frame failed before it, and
    /// the reply is ready.
    Ready(Box<PooledWork>),
    /// The grey would exceed the cap now, so nothing was rendered. The input
    /// is returned unharmed and nothing is counted except the input's own
    /// charge. Any room the request held was released.
    Congested(Box<CongestedWork>),
}

/// A render the grey cap deferred.
struct CongestedWork {
    input: RenderInput,
    /// Inflight charge on decoded samples, released when they are consumed.
    sample_charge: usize,
    /// The deferred request's display request, F-246, else `None`.
    display: Option<DisplayRequest>,
    /// The request's place in the queue, taken when the cap refused it.
    place: GreyWaiter,
}

impl CongestedWork {
    /// The grey length the deferred request waits for.
    fn grey_len(&self) -> usize {
        self.input.grey_len_for(self.display)
    }
}

/// One render under the grey cap.
enum Capped {
    /// The render ran. A grey reply holds its claim. A refusal holds none.
    Rendered(Box<(Result<Preview, PreviewError>, Option<GreyClaim>)>),
    /// The cap has no room now. Nothing was rendered and nothing is held
    /// but the request's place in the queue.
    Full(GreyWaiter),
}

/// Display bytes for one frame, including all colour channels.
fn grey_bytes(width: u32, height: u32, channels: usize) -> usize {
    usize::try_from(width)
        .unwrap_or(0)
        .saturating_mul(usize::try_from(height).unwrap_or(0))
        .saturating_mul(channels)
}

/// Render `held` into this worker's grey buffer, under the cap.
///
/// The worker's returned buffer counts inside the cap, so the admission
/// charges the larger of that buffer and the grey, and the buffer moves into
/// the reply. A returned buffer more than twice the grey is freed first, so
/// a small grey does not hold a large frame's room. `claim` is room the
/// request already waited for. A refused render leaves the buffer with the
/// worker, where it counts as returned, unless it is larger than the cap. A
/// grey larger than the cap is admitted only when no other grey is held.
fn render_capped(
    held: &crate::preview::HeldFrame,
    request: FrameRequest,
    gate: &Arc<GreyGate>,
    claim: Option<GreyClaim>,
    display: Option<DisplayRequest>,
) -> Capped {
    // F-246. A display reply is admitted by its target byte length, which
    // the cap counts before the draw, never by the source grey's.
    let len = match display {
        None => grey_bytes(held.width, held.height, held.channels()),
        Some(display) => grey_bytes(display.target[0], display.target[1], held.channels()),
    };
    with_decode_workspace(|workspace| {
        if workspace.grey.capacity() > len.saturating_mul(2) {
            let oversized = std::mem::take(&mut workspace.grey);
            let bytes = oversized.capacity();
            drop(oversized);
            gate.release_returned(bytes);
        }
        let kept = workspace.grey.capacity();
        let mut claim = match gate.admit(claim, len, kept) {
            Ok(claim) => claim,
            Err(place) => return Capped::Full(place),
        };
        let preview = match display {
            None => render_held(
                held,
                request,
                &mut workspace.scratch,
                &mut workspace.colour,
                &mut workspace.grey,
            ),
            // The display draw is charged to the same workspace and the same
            // claim, by the target length above.
            Some(display) => crate::display::render_display_held(held, request, display, workspace)
                .map(|drawn| drawn.preview),
        };
        let reply = grey_capacity(&preview);
        // A refused render can leave its buffer here. One larger than the cap
        // is never kept, so it is freed before the settle.
        if workspace.grey.capacity() > gate.cap() {
            drop(std::mem::take(&mut workspace.grey));
        }
        gate.settle(&mut claim, reply, workspace.grey.capacity());
        detach_grey(reply);
        match preview {
            Ok(preview) => Capped::Rendered(Box::new((Ok(preview), Some(claim)))),
            // The claim holds nothing after the settle.
            Err(error) => Capped::Rendered(Box::new((Err(error), None))),
        }
    })
}

/// Wait for grey cap room, up to the write timeout, while the client waits.
///
/// `place` is the request's place in the queue, taken when the cap first
/// refused it. The request is admitted when it reaches the head and its grey
/// fits. While it waits the workers free their returned buffers and a written
/// reply's buffer is freed rather than kept. `None` means the client is gone
/// or the deadline passed, and nothing is held. Every return drops `place`,
/// which leaves the queue and wakes the next waiter.
fn wait_for_grey(
    gate: &Arc<GreyGate>,
    place: GreyWaiter,
    stream: Option<&TcpStream>,
) -> Option<GreyClaim> {
    wait_for_grey_until(
        gate,
        place,
        stream,
        Instant::now() + WRITE_TIMEOUT,
        LIVE_POLL,
    )
}

/// How often a waiting request checks that its client is still there. A
/// closed peer wakes nothing, so this poll is how a gone client leaves the
/// queue. Admission does not rely on it, since a release or a departure from
/// the queue wakes the waiters.
const LIVE_POLL: Duration = Duration::from_millis(50);

fn wait_for_grey_until(
    gate: &Arc<GreyGate>,
    place: GreyWaiter,
    stream: Option<&TcpStream>,
    deadline: Instant,
    poll: Duration,
) -> Option<GreyClaim> {
    let live = || stream.is_none_or(peer_open);
    loop {
        let now = Instant::now();
        let slice = deadline.saturating_duration_since(now).min(poll);
        if let Some(claim) = gate.wait_turn(&place, slice) {
            return Some(claim);
        }
        if !live() || Instant::now() >= deadline {
            return None;
        }
    }
}

/// Render a body-form frame the cap delayed, on whichever worker is free.
///
/// `claim` is the room the caller waited for. A refused render releases it.
/// The frame comes back either way, so its samples are recycled.
fn render_decoded(
    held: Box<crate::preview::HeldFrame>,
    request: FrameRequest,
    display: Option<DisplayRequest>,
    gate: &Arc<GreyGate>,
    claim: GreyClaim,
) -> (
    Capped,
    Box<crate::preview::HeldFrame>,
    crate::preview::PhaseRecord,
) {
    let rendered = render_capped(&held, request, gate, Some(claim), display);
    (rendered, held, phases())
}

fn grey_busy_reply() -> Reply {
    text_reply(503, Some("busy"), "the grey reply cap has no room")
}

fn preview_held_on_worker(
    viewer: &Viewer,
    id: FileId,
    request: FrameRequest,
    headers: &DisplayHeaders,
    stream: Option<&TcpStream>,
) -> (Reply, Option<GreyHome>) {
    if let Err(error) = validate_frame_request(request) {
        return (error_reply(error), None);
    }
    let lookup_started = profiling().then(Instant::now);
    let found = viewer.preview_source(id, request.frame);
    if let Some(started) = lookup_started {
        note_lookup(started.elapsed().as_micros());
    }
    let gate = viewer.grey_gate();
    let inflight = viewer.inflight_counter();
    let cache = viewer.cache_handle();
    let mut live = || stream.is_none_or(peer_open);
    // Grey room this request already waited for. Every early return drops
    // it, which releases it.
    let mut claim: Option<GreyClaim> = None;
    let mut decoded_here = false;
    let mut found = Some(found);
    for _ in 0..GREY_ROUNDS {
        let mut found = match found.take() {
            Some(found) => found,
            None => viewer.preview_source(id, request.frame),
        };
        // Kept to the end of this round, after the frame is stored, so a
        // forget made during the decode is not undone by the store.
        let _flight = found.take_flight();
        let home = match &found {
            PreviewSource::Hit(frame) => frame.worker(),
            PreviewSource::Shared(bytes) => bytes.worker(),
            PreviewSource::Gone => return (gone(), None),
            PreviewSource::VideoRequired => {
                return (error_reply(PreviewError::VideoFrameRequired), None);
            }
        };
        // The display headers resolve after the held-file check above, so a
        // gone file with an unusable target answers 410, F-246.
        let display = match display_request_from(headers) {
            Ok(display) => display,
            Err(reply) => return (reply, None),
        };
        let Some(permit) = viewer.acquire_decode(home, &mut live) else {
            return (busy_reply(), None);
        };
        let worker = permit.worker();
        let retire = permit.retire();
        let job_gate = Arc::clone(&gate);
        let job_cache = cache.clone();
        let job_inflight = Arc::clone(&inflight);
        let job_claim = claim.take();
        // A job that does not run drops its closure, and the claim in it.
        let Some(outcome) = permit.call(move || {
            pooled_preview(
                found,
                request,
                display,
                job_claim,
                &job_inflight,
                &job_gate,
                &job_cache,
            )
        }) else {
            return (busy_reply(), None);
        };
        let work = match outcome {
            PooledOutcome::Ready(work) => work,
            PooledOutcome::ReconstructionBusy => return (reconstruction_busy_reply(), None),
            PooledOutcome::Congested(congested) => {
                debug_assert_eq!(congested.place.grey_len(), congested.grey_len());
                let place = congested.place;
                // The frame goes into the cache before the wait, so a waiting
                // request holds no frame and no permit. After the wait it
                // looks the frame up again.
                if let RenderInput::Decoded(held) = congested.input {
                    decoded_here = true;
                    let _kept = viewer.store_frame_with(
                        id,
                        request.frame,
                        *held,
                        Some(worker),
                        Some(retire),
                    );
                }
                if congested.sample_charge > 0 {
                    viewer.leave_inflight(congested.sample_charge);
                }
                drop(permit);
                let Some(waited) = wait_for_grey(&gate, place, stream) else {
                    return (grey_busy_reply(), None);
                };
                claim = Some(waited);
                continue;
            }
        };
        if work.gone {
            return (gone(), None);
        }
        merge_worker_phases(work.phase);
        if let Some(decoded) = work.decoded {
            let _kept = viewer.store_frame_with(
                id,
                request.frame,
                decoded.held,
                Some(worker),
                Some(retire),
            );
            if decoded.sample_charge > 0 {
                viewer.leave_inflight(decoded.sample_charge);
            }
            #[cfg(test)]
            viewer.trace_inflight("frame");
        }
        let source = if work.fresh || decoded_here {
            "decoded"
        } else {
            "held"
        };
        return reply_with_home(
            from_preview_with_source(work.preview, work.source),
            source,
            permit,
            work.claim,
        );
    }
    (grey_busy_reply(), None)
}

/// Rounds a held preview may take. The second round holds room for the
/// frame's whole grey, which the cap always admits, so a third is not needed.
/// A grey larger than the cap reserves room only when nothing else is held,
/// and nothing else enters while it holds that room, so it is admitted too.
const GREY_ROUNDS: usize = 2;

/// One held preview on a decode worker.
///
/// `claim` is grey room the caller already waited for. The job takes it
/// over: it is in the reply's claim, or released here, on every outcome.
fn pooled_preview(
    found: PreviewSource,
    request: FrameRequest,
    display: Option<DisplayRequest>,
    claim: Option<GreyClaim>,
    inflight: &std::sync::atomic::AtomicUsize,
    gate: &Arc<GreyGate>,
    cache: &CacheHandle,
) -> PooledOutcome {
    let before = decode_ticks();
    match found {
        unavailable @ (PreviewSource::Gone | PreviewSource::VideoRequired) => {
            drop(claim);
            let gone = matches!(unavailable, PreviewSource::Gone);
            PooledOutcome::Ready(Box::new(PooledWork {
                gone,
                preview: Err(if gone {
                    PreviewError::Frame
                } else {
                    PreviewError::VideoFrameRequired
                }),
                source: None,
                claim: None,
                fresh: false,
                phase: phases(),
                decoded: None,
            }))
        }
        PreviewSource::Hit(held) => {
            let source = display.is_some().then_some([held.width, held.height]);
            match render_capped(&held, request, gate, claim, display) {
                Capped::Full(place) => PooledOutcome::Congested(Box::new(CongestedWork {
                    input: RenderInput::Hit(held),
                    sample_charge: 0,
                    display,
                    place,
                })),
                Capped::Rendered(done) => PooledOutcome::Ready(Box::new(PooledWork {
                    gone: false,
                    preview: done.0,
                    source,
                    claim: done.1,
                    fresh: false,
                    phase: phases(),
                    decoded: None,
                })),
            }
        }
        PreviewSource::Shared(bytes) => {
            let mut samples = Vec::new();
            let mut sample_charge = 0_usize;
            let decoded = with_decode_workspace(|workspace| {
                decode_held_with_status(
                    bytes.as_slice(),
                    request.frame,
                    &mut workspace.native,
                    &mut samples,
                    &mut |capacity| {
                        sample_charge = capacity;
                        inflight.fetch_add(capacity, std::sync::atomic::Ordering::Relaxed);
                    },
                    &mut |len, overhead| cache.claim_sample_buffer(len, overhead),
                )
            });
            drop(bytes);
            match decoded {
                Ok(held) => {
                    let source = display.is_some().then_some([held.width, held.height]);
                    match render_capped(&held, request, gate, claim, display) {
                        Capped::Full(place) => PooledOutcome::Congested(Box::new(CongestedWork {
                            input: RenderInput::Decoded(Box::new(held)),
                            sample_charge,
                            display,
                            place,
                        })),
                        Capped::Rendered(done) => {
                            let (preview, claim) = *done;
                            PooledOutcome::Ready(Box::new(PooledWork {
                                gone: false,
                                preview,
                                source,
                                claim,
                                fresh: decode_ticks() != before,
                                phase: phases(),
                                decoded: Some(DecodedWork {
                                    held,
                                    sample_charge,
                                }),
                            }))
                        }
                    }
                }
                Err(error) => {
                    drop(claim);
                    cache.recycle_sample_buffer(std::mem::take(&mut samples));
                    if sample_charge > 0 {
                        Viewer::release_counter(inflight, sample_charge);
                    }
                    if error == PreviewDecodeRefusal::ReconstructionBusy {
                        return PooledOutcome::ReconstructionBusy;
                    }
                    PooledOutcome::Ready(Box::new(PooledWork {
                        gone: false,
                        preview: Err(error.into()),
                        source: None,
                        claim: None,
                        fresh: false,
                        phase: phases(),
                        decoded: None,
                    }))
                }
            }
        }
    }
}

fn grey_capacity(preview: &Result<Preview, PreviewError>) -> usize {
    match preview {
        Ok(preview) => preview.grey.capacity(),
        Err(_) => 0,
    }
}

fn preview_held(
    viewer: &Viewer,
    id: FileId,
    request: FrameRequest,
    headers: &DisplayHeaders,
    stream: Option<&TcpStream>,
) -> (Reply, Option<GreyHome>) {
    if viewer.schedules() {
        return preview_held_on_worker(viewer, id, request, headers, stream);
    }
    if let Err(error) = validate_frame_request(request) {
        return (error_reply(error), None);
    }
    let before = decode_ticks();
    let lookup_started = profiling().then(Instant::now);
    let found = viewer.preview_source(id, request.frame);
    if let Some(started) = lookup_started {
        note_lookup(started.elapsed().as_micros());
    }
    // The display headers resolve here, after the held-file lookup could
    // refuse a gone file and after the frame and window checks above, so a
    // gone file with an unusable target answers 410 and the page's re-post
    // recovery runs, F-246.
    let display = match found {
        PreviewSource::Gone => return (gone(), None),
        PreviewSource::VideoRequired => {
            return (error_reply(PreviewError::VideoFrameRequired), None);
        }
        PreviewSource::Hit(_) | PreviewSource::Shared(_) => match display_request_from(headers) {
            Ok(display) => display,
            Err(reply) => return (reply, None),
        },
    };
    // A free permit serves the request already read, including a client that
    // has finished sending. A thread waits for a permit only while that client
    // is still there, so a closed peer does not keep the connection slot.
    let mut live = || stream.is_none_or(peer_open);
    let Some(mut loan) = viewer.loan_workspace(&mut live) else {
        return (busy_reply(), None);
    };
    let workspace = &mut loan.workspace;
    // The display reply's source extent, F-246. Every source-size reply
    // leaves this `None` and keeps its own extent.
    let mut source = None;
    let preview = match found {
        PreviewSource::Gone => return (gone(), None),
        PreviewSource::VideoRequired => {
            return (error_reply(PreviewError::VideoFrameRequired), None);
        }
        PreviewSource::Hit(held) => match display {
            None => render_held(
                &held,
                request,
                &mut workspace.scratch,
                &mut workspace.colour,
                &mut workspace.grey,
            ),
            Some(display) => {
                source = Some([held.width, held.height]);
                crate::display::render_display_held(&held, request, display, workspace)
                    .map(|drawn| drawn.preview)
            }
        },
        PreviewSource::Shared(mut bytes) => {
            // The posted file stays in the cache for the whole decode.
            // The sample buffer is inflight only until it is stored. The
            // flight is kept until after the store, so a forget made during
            // the decode is not undone by it.
            let _flight = bytes.take_flight();
            let mut samples = Vec::new();
            let mut sample_charge = 0_usize;
            let cache = viewer.cache_handle();
            let decoded = decode_held_with_status(
                &bytes,
                request.frame,
                &mut workspace.native,
                &mut samples,
                &mut |capacity| {
                    sample_charge = capacity;
                    viewer.enter_inflight(capacity);
                    #[cfg(test)]
                    viewer.trace_inflight("decoding");
                },
                &mut |len, overhead| cache.claim_sample_buffer(len, overhead),
            );
            drop(bytes);
            match decoded {
                Ok(held) => {
                    let held = viewer.store_frame(id, request.frame, held);
                    if sample_charge > 0 {
                        viewer.leave_inflight(sample_charge);
                    }
                    #[cfg(test)]
                    viewer.trace_inflight("frame");
                    match display {
                        None => render_held(
                            &held,
                            request,
                            &mut workspace.scratch,
                            &mut workspace.colour,
                            &mut workspace.grey,
                        ),
                        Some(display) => {
                            source = Some([held.width, held.height]);
                            crate::display::render_display_held(&held, request, display, workspace)
                                .map(|drawn| drawn.preview)
                        }
                    }
                }
                Err(error) => {
                    viewer.recycle_sample_buffer(std::mem::take(&mut samples));
                    if sample_charge > 0 {
                        viewer.leave_inflight(sample_charge);
                    }
                    if error == PreviewDecodeRefusal::ReconstructionBusy {
                        loan.note_growth();
                        return (reconstruction_busy_reply(), None);
                    }
                    Err(error.into())
                }
            }
        }
    };
    loan.note_growth();
    let mut reply = from_preview_with_source(preview, source);
    if reply.status == 200 {
        reply.source = Some(if decode_ticks() == before {
            "held"
        } else {
            "decoded"
        });
    }
    (reply, None)
}

/// Colour reads borrow reusable, counted conversion storage. Monochrome
/// retains its existing route without acquiring an additional permit.
fn with_colour_workspace<E>(
    viewer: &Viewer,
    held: &crate::preview::HeldFrame,
    stream: Option<&TcpStream>,
    read: impl FnOnce(&mut crate::colour::ColourScratch) -> Result<String, E>,
) -> Option<Result<String, E>> {
    if held.channels() == 1 {
        return Some(read(&mut crate::colour::ColourScratch::default()));
    }
    let mut live = || stream.is_none_or(peer_open);
    let mut loan = viewer.loan_workspace(&mut live)?;
    let result = read(&mut loan.workspace.colour);
    loan.note_growth();
    Some(result)
}

/// `POST /value`: the modality value at each point of one held frame.
///
/// The file arrives once through `/file` and is named here by its id, with
/// no body. A frame the process holds is read where it is. A frame it does
/// not hold is decoded once from the held bytes, on a decode worker for the
/// process server, and stored, so a later `/value` or `/preview` of that
/// frame is served from it. The window headers are not read.
fn value_route(viewer: &Viewer, request: &Request, stream: Option<&TcpStream>) -> Reply {
    let Some(id) = request.file_id else {
        return text_reply(400, Some("header"), "a value request names a file id");
    };
    if !request.body.is_empty() {
        return text_reply(
            400,
            Some("header"),
            "a file id and a body cannot be sent together",
        );
    }
    let points = match parse_points(&request.points) {
        Some(points) => points,
        None => return text_reply(400, Some("points"), "the point list is not usable"),
    };
    let frame = request.frame.frame;
    let read = |held: &crate::preview::HeldFrame| {
        with_colour_workspace(viewer, held, stream, |scratch| {
            value_json_with_scratch(held, frame, &points, scratch)
        })
    };
    let (result, source) = match viewer.preview_source(id, frame) {
        PreviewSource::Gone => return gone(),
        PreviewSource::VideoRequired => return error_reply(PreviewError::VideoFrameRequired),
        PreviewSource::Hit(held) => (read(&held), "held"),
        PreviewSource::Shared(bytes) => match decode_for_value(viewer, id, frame, bytes, stream) {
            Ok(Some(held)) => (read(&held), "decoded"),
            Ok(None) => return busy_reply(),
            Err(error) => return error_reply(error),
        },
    };
    match result {
        Some(Ok(json)) => {
            let mut reply = bare(200, "application/json; charset=utf-8", json.into_bytes());
            reply.source = Some(source);
            reply
        }
        Some(Err(error)) => error_reply(error),
        None => busy_reply(),
    }
}

/// One measurement of a held file, named by id.
///
/// The body is the point list and nothing else, so this is the one id
/// route whose body is not refused. The frame is read through the same
/// held-frame path `/value` uses, and the window headers are not read.
fn measure_route(viewer: &Viewer, request: &Request, stream: Option<&TcpStream>) -> Reply {
    let Some(id) = request.file_id else {
        return text_reply(400, Some("header"), "a measure request names a file id");
    };
    let Some(shape) = request.shape.as_deref().and_then(MeasureShape::from_token) else {
        return text_reply(400, Some("header"), "a measure request names one shape");
    };
    let frame = request.frame.frame;
    // F-263 phase 1. The spline and livewire bodies carry their own spec
    // token, D2, so those two shapes read a different grammar through
    // `spec_measure_route`. Everything else reads the point list.
    if shape == MeasureShape::Spline || shape == MeasureShape::Livewire {
        return spec_measure_route(viewer, id, frame, shape, request, stream);
    }
    let points = match parse_measure_points(&request.body) {
        Some(points) if shape.accepts(points.len()) => points,
        _ => return text_reply(400, Some("points"), "the point list is not usable"),
    };
    let statistics = crate::statistics::StatisticsRequest::new(&viewer.statistics);
    let read = |held: &crate::preview::HeldFrame| {
        with_colour_workspace(viewer, held, stream, |scratch| {
            measure_json_with_scratch(held, frame, shape, &points, scratch, Some(&statistics))
        })
    };
    let (result, source) = match viewer.preview_source(id, frame) {
        PreviewSource::Gone => return gone(),
        PreviewSource::VideoRequired => return error_reply(PreviewError::VideoFrameRequired),
        PreviewSource::Hit(held) => (read(&held), "held"),
        PreviewSource::Shared(bytes) => match decode_for_value(viewer, id, frame, bytes, stream) {
            Ok(Some(held)) => (read(&held), "decoded"),
            Ok(None) => return busy_reply(),
            Err(error) => return error_reply(error),
        },
    };
    match result {
        Some(Ok(json)) => {
            let mut reply = bare(200, "application/json; charset=utf-8", json.into_bytes());
            reply.source = Some(source);
            reply.statistics_provider = Some(statistics.provider());
            reply
        }
        Some(Err(error)) => error_reply(error),
        None => busy_reply(),
    }
}

/// One refusal of the spline and livewire bodies of `/measure`: the four
/// named livewire sentences ride their own codes, and the shared
/// vocabulary rides `PreviewError`, so the route's sentence set stays
/// closed.
enum SpecRefusal {
    Preview(PreviewError),
    Named(&'static str, String),
}

/// The spline and livewire bodies of `/measure`, F-263 phase 1.
///
/// The spline body is `<type> x,y ...` and the livewire body is
/// `<centre>,<width>,<FUNCTION> <mode> x,y ...`, D2. Both are parsed
/// before any decode, the way `measure_route` validates its point list,
/// the read goes through the same held-frame path `measure_route` uses,
/// and a named livewire refusal answers its own code and sentence while a
/// shared refusal answers through `error_reply`.
fn spec_measure_route(
    viewer: &Viewer,
    id: FileId,
    frame: u32,
    shape: MeasureShape,
    request: &Request,
    stream: Option<&TcpStream>,
) -> Reply {
    let unusable = || text_reply(400, Some("points"), "the point list is not usable");
    let spline = if shape == MeasureShape::Spline {
        match parse_spline_body(&request.body) {
            Some(body) => Some((body.kind, body.points)),
            None => return unusable(),
        }
    } else {
        None
    };
    let livewire = if shape == MeasureShape::Livewire {
        match parse_livewire_body(&request.body) {
            Some(body) => Some(body),
            None => return unusable(),
        }
    } else {
        None
    };
    let statistics = crate::statistics::StatisticsRequest::new(&viewer.statistics);
    let read = |held: &crate::preview::HeldFrame| {
        with_colour_workspace(viewer, held, stream, |scratch| match (&spline, &livewire) {
            (Some((kind, points)), _) => {
                spline_json_with_scratch(held, frame, *kind, points, scratch, Some(&statistics))
                    .map_err(SpecRefusal::Preview)
            }
            (_, Some(body)) => {
                livewire_json_with_scratch(held, frame, body, scratch, Some(&statistics)).map_err(
                    |refusal| match refusal {
                        LivewireRefusal::Preview(error) => SpecRefusal::Preview(error),
                        other => SpecRefusal::Named(other.code(), other.sentence()),
                    },
                )
            }
            _ => Err(SpecRefusal::Preview(PreviewError::Degenerate)),
        })
    };
    let (result, source) = match viewer.preview_source(id, frame) {
        PreviewSource::Gone => return gone(),
        PreviewSource::VideoRequired => return error_reply(PreviewError::VideoFrameRequired),
        PreviewSource::Hit(held) => (read(&held), "held"),
        PreviewSource::Shared(bytes) => match decode_for_value(viewer, id, frame, bytes, stream) {
            Ok(Some(held)) => (read(&held), "decoded"),
            Ok(None) => return busy_reply(),
            Err(error) => return error_reply(error),
        },
    };
    match result {
        Some(Ok(json)) => {
            let mut reply = bare(200, "application/json; charset=utf-8", json.into_bytes());
            reply.source = Some(source);
            reply.statistics_provider = Some(statistics.provider());
            reply
        }
        Some(Err(SpecRefusal::Preview(error))) => error_reply(error),
        Some(Err(SpecRefusal::Named(code, sentence))) => text_reply(400, Some(code), &sentence),
        None => busy_reply(),
    }
}

/// `POST /histogram`: the 256-bin modality histogram of one frame or region.
///
/// The image form is an empty body beside the id. The region form names
/// `X-Ocelli-Shape` and carries the same point list `/measure` reads, so no
/// new tracked header is needed. The shape is validated before any decode,
/// the read goes through the same held-frame path `/value` and `/measure`
/// use, and the reply's `X-Ocelli-Source` marks it `held` or `decoded` as
/// `measure_route` does. The walk's own refusals answer through
/// `error_reply`, and the histogram's colour and padding refusals answer
/// 400 with their own codes and the literal sentences the design plan
/// states.
fn histogram_route(viewer: &Viewer, request: &Request, stream: Option<&TcpStream>) -> Reply {
    let Some(id) = request.file_id else {
        return text_reply(400, Some("header"), "a histogram request names a file id");
    };
    // The image form is an empty body. A shape token that is not a region,
    // or one the vocabulary refuses, is a header refusal before any decode.
    let form = match request.shape.as_deref() {
        None => {
            if !request.body.is_empty() {
                return text_reply(
                    400,
                    Some("header"),
                    "a file id and a body cannot be sent together",
                );
            }
            None
        }
        Some(token) => {
            let Some(shape) = MeasureShape::from_token(token).filter(|shape| {
                matches!(
                    shape,
                    MeasureShape::Rectangle | MeasureShape::Ellipse | MeasureShape::Freeform
                )
            }) else {
                return text_reply(
                    400,
                    Some("header"),
                    "a histogram request names a region shape",
                );
            };
            let points = match parse_measure_points(&request.body) {
                Some(points) if shape.accepts(points.len()) => points,
                _ => return text_reply(400, Some("points"), "the point list is not usable"),
            };
            Some((shape, points))
        }
    };
    let frame = request.frame.frame;
    let statistics = crate::statistics::StatisticsRequest::new(&viewer.statistics);
    let read = |held: &crate::preview::HeldFrame| -> Result<String, Reply> {
        match histogram_json(
            held,
            frame,
            match &form {
                None => HistogramForm::Image,
                Some((shape, points)) => HistogramForm::Region(*shape, points),
            },
            Some(&statistics),
        ) {
            Ok(json) => Ok(json),
            Err(HistogramRefusal::Walk(error)) => Err(error_reply(error)),
            Err(HistogramRefusal::Colour) => Err(text_reply(
                400,
                Some("histogram-colour"),
                "a colour frame has no modality histogram",
            )),
            Err(HistogramRefusal::Padding) => Err(padding_reply(form.is_some())),
        }
    };
    let (result, source) = match viewer.preview_source(id, frame) {
        PreviewSource::Gone => return gone(),
        PreviewSource::VideoRequired => return error_reply(PreviewError::VideoFrameRequired),
        PreviewSource::Hit(held) => (read(&held), "held"),
        PreviewSource::Shared(bytes) => match decode_for_value(viewer, id, frame, bytes, stream) {
            Ok(Some(held)) => (read(&held), "decoded"),
            Ok(None) => return busy_reply(),
            Err(error) => return error_reply(error),
        },
    };
    match result {
        Ok(json) => {
            let mut reply = bare(200, "application/json; charset=utf-8", json.into_bytes());
            reply.source = Some(source);
            reply.statistics_provider = Some(statistics.provider());
            reply
        }
        Err(reply) => reply,
    }
}

/// The all-padding refusal, sentence per form. The route parsed the form, so
/// the route picks the sentence and the refusal type stays form-free.
fn padding_reply(region: bool) -> Reply {
    if region {
        text_reply(
            400,
            Some("histogram"),
            "every sample of this region is a padding value, so there is no histogram",
        )
    } else {
        text_reply(
            400,
            Some("histogram"),
            "every sample of this frame is a padding value, so there is no histogram",
        )
    }
}

/// `POST /link`: where linked viewports move and where their lines go.
///
/// The body carries every plane the answer needs, so this process holds
/// nothing between requests and reads no file. A body it would not write is
/// `400` with `X-Ocelli-Error: link`.
fn link_route(request: &Request) -> Reply {
    match link_json(&request.body) {
        Ok(json) => bare(200, "application/json; charset=utf-8", json.into_bytes()),
        Err(_) => text_reply(400, Some("link"), "the link request is not usable"),
    }
}

fn time_groups_route(request: &Request) -> Reply {
    let (status, body) = match crate::time_groups::time_groups_json(&request.body) {
        Ok(value) => (200, value),
        Err(reason) => (400, serde_json::json!({"reason": reason})),
    };
    bare(
        status,
        "application/json; charset=utf-8",
        body.to_string().into_bytes(),
    )
}

/// `POST /cursor`: the patient-space linked cursor for stack targets.
///
/// The body carries every plane the answer needs, so this process holds
/// nothing between requests and reads no file. A body it would not write is
/// `400` with `X-Ocelli-Error: cursor`.
fn cursor_route(request: &Request) -> Reply {
    match cursor_json(&request.body) {
        Ok(json) => bare(200, "application/json; charset=utf-8", json.into_bytes()),
        Err(_) => text_reply(400, Some("cursor"), "the cursor request is not usable"),
    }
}

/// ASCII `x,y` pairs separated by one space, each number a finite decimal,
/// at most [`FREEFORM_POINT_CAP`] pairs. Anything else is `None`. The count
/// each shape takes is checked by the caller.
fn parse_measure_points(body: &[u8]) -> Option<Vec<ImagePoint>> {
    if body.is_empty() || !body.is_ascii() {
        return None;
    }
    let text = std::str::from_utf8(body).ok()?;
    let mut points = Vec::new();
    for pair in text.split(' ') {
        if points.len() == FREEFORM_POINT_CAP {
            return None;
        }
        let (x, y) = pair.split_once(',')?;
        let x = x.parse::<f64>().ok().filter(|value| value.is_finite())?;
        let y = y.parse::<f64>().ok().filter(|value| value.is_finite())?;
        points.push(ImagePoint { x, y });
    }
    Some(points)
}

/// `x,y` pairs separated by one space, each number a finite decimal, from
/// one to [`MAX_POINTS`] pairs. Anything else is `None`.
fn parse_points(header: &PointsHeader) -> Option<Vec<ImagePoint>> {
    let PointsHeader::One(text) = header else {
        return None;
    };
    if text.is_empty() {
        return None;
    }
    let mut points = Vec::new();
    for pair in text.split(' ') {
        if points.len() == MAX_POINTS {
            return None;
        }
        let (x, y) = pair.split_once(',')?;
        let x = x.parse::<f64>().ok().filter(|value| value.is_finite())?;
        let y = y.parse::<f64>().ok().filter(|value| value.is_finite())?;
        points.push(ImagePoint { x, y });
    }
    Some(points)
}

/// Fold one sampled image into the series pool.
///
/// The image is read where the cache holds it, or decoded from its held bytes
/// with the buffer a body preview takes, a parked buffer of its length or a
/// new one, never a cached frame's and never by evicting, on a decode worker
/// for the process server and in place otherwise. The frame is unpacked into
/// the permit's own scratch, which the permit keeps for its next job inside
/// F-216's permit term. The decoded samples exist only inside the job, which
/// parks them on the free list, inside `OCELLI_CACHE_MIB`, when cached and
/// free bytes fit the budget, and frees them otherwise. Nothing is stored, and the in-flight
/// charge is released in the job. The pool moves in and comes back, and is
/// `None` only when the job did not run.
fn fold_for_window(
    viewer: &Viewer,
    id: FileId,
    frame: u32,
    pool: AutoWindowPool,
    stream: Option<&TcpStream>,
) -> (Option<AutoWindowPool>, Folded) {
    let (home, source) = match viewer.preview_source(id, frame) {
        PreviewSource::Gone => return (Some(pool), Folded::Gone),
        PreviewSource::VideoRequired => return (Some(pool), Folded::Skipped),
        PreviewSource::Hit(held) => (held.worker(), WindowSource::Cached(held)),
        PreviewSource::Shared(mut bytes) => {
            let flight = bytes.take_flight();
            (bytes.worker(), WindowSource::Bytes(bytes, flight))
        }
    };
    let job = WindowJob {
        source,
        frame,
        inflight: viewer.inflight_counter(),
        cache: viewer.cache_handle(),
    };
    let mut live = || stream.is_none_or(peer_open);
    if viewer.schedules() {
        let Some(permit) = viewer.acquire_decode(home, &mut live) else {
            return (Some(pool), Folded::Busy);
        };
        let ran = permit.call(move || {
            let mut pool = pool;
            let folded = with_decode_workspace(|workspace| job.run(&mut pool, workspace));
            (pool, folded)
        });
        return match ran {
            Some((pool, folded)) => (Some(pool), folded),
            None => (None, Folded::Busy),
        };
    }
    let Some(mut loan) = viewer.loan_workspace(&mut live) else {
        return (Some(pool), Folded::Busy);
    };
    let mut pool = pool;
    let folded = job.run(&mut pool, &mut loan.workspace);
    loan.note_growth();
    (Some(pool), folded)
}

/// Where a sampled image is read from inside its decode job.
enum WindowSource {
    /// A frame the cache holds. Read where it is.
    Cached(Arc<CachedFrame>),
    /// The posted bytes, decoded for the pool alone, and the decode's flight.
    Bytes(SharedBytes, Option<Flight>),
}

/// One sampled image's work inside its decode permit.
struct WindowJob {
    source: WindowSource,
    frame: u32,
    inflight: Arc<std::sync::atomic::AtomicUsize>,
    cache: CacheHandle,
}

impl WindowJob {
    fn run(self, pool: &mut AutoWindowPool, workspace: &mut Workspace) -> Folded {
        let Self {
            source,
            frame,
            inflight,
            cache,
        } = self;
        let (bytes, flight) = match source {
            WindowSource::Cached(held) => return fold(pool, &held, &mut workspace.scratch),
            WindowSource::Bytes(bytes, flight) => (bytes, flight),
        };
        let mut samples = Vec::new();
        let mut sample_charge = 0_usize;
        let decoded = decode_held(
            bytes.as_slice(),
            frame,
            &mut workspace.native,
            &mut samples,
            &mut |capacity| {
                sample_charge = capacity;
                inflight.fetch_add(capacity, std::sync::atomic::Ordering::Relaxed);
            },
            &mut |len, _| cache.claim_parked_buffer(len),
        );
        drop(bytes);
        let folded = match decoded {
            Ok(held) => {
                let folded = fold(pool, &held, &mut workspace.scratch);
                if let Some(buffer) = held.into_packed_samples() {
                    samples = buffer;
                }
                folded
            }
            Err(_) => Folded::Skipped,
        };
        cache.recycle_sample_buffer(std::mem::take(&mut samples));
        if sample_charge > 0 {
            Viewer::release_counter(&inflight, sample_charge);
        }
        drop(flight);
        folded
    }
}

/// Decode one frame of a held file for `/value` and `/measure`, and store it.
///
/// The decode is the one `/preview` runs on a frame miss, with the same
/// inflight charge and sample buffer, and no grey. The process server runs
/// it on a decode worker. `Ok(None)` means no decode slot was free while the
/// client waited.
fn decode_for_value(
    viewer: &Viewer,
    id: FileId,
    frame: u32,
    mut bytes: SharedBytes,
    stream: Option<&TcpStream>,
) -> Result<Option<Arc<CachedFrame>>, PreviewError> {
    // Kept until this returns, after the store, so a forget made during the
    // decode is not undone by it.
    let _flight = bytes.take_flight();
    let mut live = || stream.is_none_or(peer_open);
    if viewer.schedules() {
        let Some(permit) = viewer.acquire_decode(bytes.worker(), &mut live) else {
            return Ok(None);
        };
        let worker = permit.worker();
        let retire = permit.retire();
        let inflight = viewer.inflight_counter();
        let cache = viewer.cache_handle();
        let Some((decoded, sample_charge)) = permit.call(move || {
            let mut samples = Vec::new();
            let mut sample_charge = 0_usize;
            let decoded = with_decode_workspace(|workspace| {
                decode_held(
                    bytes.as_slice(),
                    frame,
                    &mut workspace.native,
                    &mut samples,
                    &mut |capacity| {
                        sample_charge = capacity;
                        inflight.fetch_add(capacity, std::sync::atomic::Ordering::Relaxed);
                    },
                    &mut |len, overhead| cache.claim_sample_buffer(len, overhead),
                )
            });
            drop(bytes);
            if decoded.is_err() {
                cache.recycle_sample_buffer(std::mem::take(&mut samples));
                if sample_charge > 0 {
                    Viewer::release_counter(&inflight, sample_charge);
                }
                return (decoded, 0);
            }
            (decoded, sample_charge)
        }) else {
            return Ok(None);
        };
        let held = decoded?;
        let stored = viewer.store_frame_with(id, frame, held, Some(worker), Some(retire));
        if sample_charge > 0 {
            viewer.leave_inflight(sample_charge);
        }
        return Ok(Some(stored));
    }
    let Some(mut loan) = viewer.loan_workspace(&mut live) else {
        return Ok(None);
    };
    let mut samples = Vec::new();
    let mut sample_charge = 0_usize;
    let cache = viewer.cache_handle();
    let decoded = decode_held(
        &bytes,
        frame,
        &mut loan.workspace.native,
        &mut samples,
        &mut |capacity| {
            sample_charge = capacity;
            viewer.enter_inflight(capacity);
        },
        &mut |len, overhead| cache.claim_sample_buffer(len, overhead),
    );
    drop(bytes);
    loan.note_growth();
    let stored = match decoded {
        Ok(held) => Ok(Some(viewer.store_frame(id, frame, held))),
        Err(error) => {
            viewer.recycle_sample_buffer(std::mem::take(&mut samples));
            Err(error)
        }
    };
    if sample_charge > 0 {
        viewer.leave_inflight(sample_charge);
    }
    stored
}

fn file_route(viewer: &Viewer, request: Request, charge: &mut BodyCharge<'_>) -> Reply {
    let frame = request.frame.frame;
    let page = request.page;
    let compare_hold = request.compare_hold;
    let body = request.body;
    // The one inspection of the post, run by a decode worker for the process
    // server and in place otherwise, so both paths run the same code.
    let inspect = move |body: Vec<u8>| {
        let (result, replies) = inspect_post(&body, frame, KEPT_INSPECT_CAP);
        (result, replies, body)
    };
    let inspected = if let Some(slot) = charge.slot.as_ref() {
        let worker = slot.worker();
        let retire = slot.retire();
        slot.call(move || {
            let (result, replies, body) = inspect(body);
            (result, replies, body, Some(worker), Some(retire))
        })
    } else {
        let (result, replies, body) = inspect(body);
        Some((result, replies, body, None, None))
    };
    let Some((result, replies, body, worker, retire)) = inspected else {
        return busy_reply();
    };
    match result {
        Ok(json) => {
            // Leave inflight before the bytes are visible in the LRU.
            charge.release_for_cache();
            let mut reply = bare(200, "application/json; charset=utf-8", json.into_bytes());
            match viewer.insert_posted(body, worker, retire, page) {
                Some(id) => {
                    // A per-frame multiframe's replies outlive the posted
                    // bytes, so a frame's windows are asked for by id after
                    // every frame is held.
                    if let Some(replies) = replies {
                        viewer.keep_inspect(id, replies);
                    }
                    // F-310 amendment. Held before the id is answered, so no
                    // decode of it can run first.
                    if let (Some(compare), Some(page)) = (compare_hold, page) {
                        viewer.hold_for_compare(id, page, compare);
                    }
                    reply.file_id = Some(id.header_value());
                    reply.held_flag = Some(1);
                }
                None => reply.held_flag = Some(0),
            }
            #[cfg(test)]
            viewer.trace_inflight("cached");
            reply
        }
        Err(error) => {
            if let Some(slot) = charge.slot.as_ref() {
                retire_bytes(&slot.retire(), body);
            } else {
                drop(body);
            }
            error_reply(error)
        }
    }
}

/// `POST /inspect` by body, or by a held file's id with no body.
///
/// The id form lets the page ask again for another frame's windows without
/// posting the file again. It has `/headers`' shape: an id with a body is
/// refused and an id the process no longer holds is 410.
fn inspect_route(viewer: &Viewer, request: &Request) -> Reply {
    if request.file_id.is_some() && !request.body.is_empty() {
        return text_reply(
            400,
            Some("header"),
            "a file id and a body cannot be sent together",
        );
    }
    if let Some(id) = request.file_id {
        if let Some(reply) = viewer.kept_reply(id, request.frame.frame) {
            return bare(200, "application/json; charset=utf-8", reply.into_bytes());
        }
        return match viewer.metadata_reader(id) {
            Ok(Some(reader)) => json_or_error(inspect_json(reader.bytes(), request.frame.frame)),
            Ok(None) => gone(),
            Err(_) => busy_reply(),
        };
    }
    json_or_error(inspect_json(&request.body, request.frame.frame))
}

/// `POST /region`: the least and greatest modality value inside a
/// rectangle of one held frame, and how many pixel centres it holds.
///
/// By id only, with no body, through the held-frame path `/value` uses. The
/// page turns the two numbers into a window with `windowRegion` from
/// `@ocelli/core`, so this process does not compute a window.
fn region_route(viewer: &Viewer, request: &Request, stream: Option<&TcpStream>) -> Reply {
    let Some(id) = request.file_id else {
        return text_reply(400, Some("header"), "a region request names a file id");
    };
    if !request.body.is_empty() {
        return text_reply(
            400,
            Some("header"),
            "a file id and a body cannot be sent together",
        );
    }
    let Some(rect) = request.region.as_deref().and_then(parse_region) else {
        return text_reply(400, Some("header"), "the region rectangle is not usable");
    };
    let frame = request.frame.frame;
    let (result, source) = match viewer.preview_source(id, frame) {
        PreviewSource::Gone => return gone(),
        PreviewSource::VideoRequired => return error_reply(PreviewError::VideoFrameRequired),
        PreviewSource::Hit(held) => (region_extent(&held, rect), "held"),
        PreviewSource::Shared(bytes) => match decode_for_value(viewer, id, frame, bytes, stream) {
            Ok(Some(held)) => (region_extent(&held, rect), "decoded"),
            Ok(None) => return busy_reply(),
            Err(error) => return error_reply(error),
        },
    };
    match result {
        Ok(extent) => {
            let mut reply = bare(
                200,
                "application/json; charset=utf-8",
                region_json(extent).into_bytes(),
            );
            reply.source = Some(source);
            reply
        }
        Err(error) => error_reply(error),
    }
}

/// `x0,y0,x1,y1`, four finite ASCII decimals in page image pixels, or `None`.
fn parse_region(text: &str) -> Option<[f64; 4]> {
    let mut rect = [0.0_f64; 4];
    let mut parts = text.split(',');
    for slot in &mut rect {
        let part = parts.next()?;
        if part.is_empty() || !part.is_ascii() {
            return None;
        }
        let value = part.parse::<f64>().ok()?;
        if !value.is_finite() {
            return None;
        }
        *slot = value;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(rect)
}

fn headers_route(viewer: &Viewer, request: &Request) -> Reply {
    if let Some(id) = request.file_id {
        if !request.body.is_empty() {
            return text_reply(
                400,
                Some("header"),
                "a file id and a body cannot be sent together",
            );
        }
        // A prepared video source's metadata Part 10 is rewritten in tag
        // order, so its parse alone cannot raise F-249's out-of-order notice.
        // The flag the preparation recorded raises it for the original
        // stream's order, as /metadata/compare's refusal does. A posted body
        // is the original stream, so its parse reports the order itself.
        return match viewer.metadata_reader(id) {
            Ok(Some(reader)) => json_or_error(headers_json_with_recorded_order(
                reader.bytes(),
                reader.tags_out_of_order(),
            )),
            Ok(None) => gone(),
            Err(_) => busy_reply(),
        };
    }
    json_or_error(headers_json(&request.body))
}

/// `POST /metadata/compare`: the metadata comparison of two held files.
///
/// The body is JSON naming two held file ids, `a` and `b`. Anything else is
/// refused with one fixed sentence that names no value. Each side is read
/// through the held metadata reader, as `/headers` reads it. An id the
/// process no longer holds is 410, and a reader that cannot be acquired is
/// the busy 503. A side that is not Part 10 gets the refusal `/headers`
/// gives, and an incomplete comparison is 400 `compare-incomplete`. The
/// row JSON is the reply and is never logged.
fn compare_route(viewer: &Viewer, request: &Request) -> Reply {
    let (named, reply) = match compare_ids(request) {
        Ok([a, b]) => (vec![a, b], compare_held(viewer, a, b)),
        Err(refused) => (Vec::new(), refused),
    };
    // F-310 amendment. The compare has settled, whatever it answered and
    // even when its body named no two ids, so the holds of its page
    // numbered at or before it leave now.
    viewer.release_compare(&named, request.page, request.compare_hold);
    reply
}

/// The two held ids a compare body names, or the refusal it answers.
fn compare_ids(request: &Request) -> Result<[FileId; 2], Reply> {
    let refused = || text_reply(400, Some("compare"), "the body must name two held file ids");
    let Ok(body) = serde_json::from_slice::<serde_json::Value>(&request.body) else {
        return Err(refused());
    };
    let Some(fields) = body.as_object() else {
        return Err(refused());
    };
    let side = |name: &str| {
        fields
            .get(name)
            .and_then(serde_json::Value::as_str)
            .and_then(FileId::parse)
            .ok_or_else(refused)
    };
    Ok([side("a")?, side("b")?])
}

/// F-310 amendment. `X-Ocelli-Hold: compare-<n>`, a decimal `u32` without
/// a sign or a leading zero.
fn parse_compare_hold(text: &str) -> Option<u32> {
    let digits = text.strip_prefix("compare-")?;
    let canonical = digits.bytes().all(|byte| byte.is_ascii_digit())
        && !digits.is_empty()
        && (digits == "0" || !digits.starts_with('0'));
    if !canonical {
        return None;
    }
    digits.parse().ok()
}

/// F-310 amendment. Place or renew the hold of the page's compare on a file
/// it already posted. 200 with no body when the posted bytes are held, 410 when they
/// are not, so the page posts the file again with the hold.
fn compare_hold_route(viewer: &Viewer, request: &Request) -> Reply {
    let (Some(id), Some(page), Some(compare)) =
        (request.file_id, request.page, request.compare_hold)
    else {
        return text_reply(
            400,
            Some("compare-hold"),
            "a compare hold names one file id, its page and its compare",
        );
    };
    if !request.body.is_empty() {
        return text_reply(400, Some("compare-hold"), "a compare hold has no body");
    }
    if viewer.hold_for_compare(id, page, compare) {
        bare(200, "text/plain; charset=utf-8", Vec::new())
    } else {
        gone()
    }
}

/// The rows of two held ids, or the refusal `/metadata/compare` answers.
fn compare_held(viewer: &Viewer, a: FileId, b: FileId) -> Reply {
    // Each side is read as /headers reads it, so a posted video that has
    // since been prepared as a video source is compared through its
    // metadata Part 10 rather than answered gone while it is still held.
    let a_reader = match viewer.metadata_reader(a) {
        Ok(Some(reader)) => reader,
        Ok(None) => return gone(),
        Err(_) => return busy_reply(),
    };
    let b_reader = match viewer.metadata_reader(b) {
        Ok(Some(reader)) => reader,
        Ok(None) => return gone(),
        Err(_) => return busy_reply(),
    };
    // A prepared side's metadata Part 10 is rewritten in tag order, so its
    // parse cannot raise F-249's out-of-order notice. The flag preparation
    // recorded refuses a comparison that would otherwise publish, as that
    // notice would. It is read after the parse, so a side that is not Part
    // 10 is refused the same way before and after the other side is
    // prepared.
    let incomplete = || {
        text_reply(
            400,
            Some("compare-incomplete"),
            &CompareError::Incomplete.to_string(),
        )
    };
    match compare_json(a_reader.bytes(), b_reader.bytes()) {
        Ok(_) if a_reader.tags_out_of_order() || b_reader.tags_out_of_order() => incomplete(),
        Ok(rows) => bare(200, "application/json; charset=utf-8", rows.into_bytes()),
        Err(CompareError::Parse(error)) => error_reply(error),
        Err(CompareError::Incomplete) => incomplete(),
    }
}

/// One JSON reply over a held file's bytes or the posted body.
///
/// An id with a body is refused, an id the process no longer holds is 410,
/// and `json`'s error is answered through [`json_or_error`].
fn held_or_body_json(
    viewer: &Viewer,
    request: &Request,
    json: fn(&[u8]) -> Result<String, PreviewError>,
) -> Reply {
    if request.file_id.is_some() && !request.body.is_empty() {
        return text_reply(
            400,
            Some("header"),
            "a file id and a body cannot be sent together",
        );
    }
    if let Some(id) = request.file_id {
        return match viewer.file_bytes(id) {
            Some(bytes) => json_or_error(json(bytes.as_slice())),
            None => gone(),
        };
    }
    json_or_error(json(&request.body))
}

/// `POST /conformance` by body, or by a held file's id with no body.
///
/// F-225. It has `/headers`' shape and error forms: an id with a body is
/// refused, an id the process no longer holds is 410, and bytes that are not
/// Part 10 get the same refusal `/headers` gives. One parse, no decode, and
/// no held frame is touched.
fn conformance_route(viewer: &Viewer, request: &Request) -> Reply {
    held_or_body_json(viewer, request, conformance_json)
}

/// `POST /forget`: drop held files and every frame of them.
///
/// The body is either ids, one `<generation>.<serial>` per line, LF
/// separated, at most [`FORGET_LINES`] of them, or the one line `page
/// <token>`, which names every file posted under that page token. Every line
/// is parsed before anything is removed, so a body with one line that is not
/// an id, or a token that is not 32 lowercase hex digits, forgets nothing and
/// is `400` with `X-Ocelli-Error: forget`. The reply counts what left, and
/// `unknown` counts the ids that held nothing. An unknown token names no id.
fn forget_route(viewer: &Viewer, request: &Request) -> Reply {
    if request.file_id.is_some() {
        return text_reply(
            400,
            Some("header"),
            "a forget request names its ids in the body",
        );
    }
    let forgotten = if let Some(rest) = request.body.strip_prefix(PAGE_WORD) {
        let token = std::str::from_utf8(rest).ok().and_then(PageToken::parse);
        let Some(token) = token else {
            return text_reply(400, Some("forget"), "the forget page token is not usable");
        };
        viewer.forget_page(token)
    } else {
        let Some(ids) = parse_forget_ids(&request.body) else {
            return text_reply(400, Some("forget"), "the forget list is not usable");
        };
        viewer.forget(&ids)
    };
    let body = format!(
        "{{\"files\":{},\"frames\":{},\"bytes\":{},\"unknown\":{}}}",
        forgotten.files, forgotten.frames, forgotten.bytes, forgotten.unknown
    );
    bare(200, "application/json; charset=utf-8", body.into_bytes())
}

/// `POST /series-window`, F-227: one window for a series of held images.
///
/// The body is one `<file id> <frame>` line per image of the series, in the
/// page's order, and nothing else. Every sampled id is checked before any is
/// decoded, and a 410 names every one that is gone. Each sampled image is
/// then read, unpacked and folded inside one decode permit by
/// [`fold_for_window`], and nothing it decodes is stored.
/// The reply's centre and width are the window's `f32` written by `Display`,
/// the shortest text that parses back to the same `f32`, which the page
/// sends back unchanged in `X-Ocelli-Series-Window`. This process keeps no
/// series state.
fn series_window_route(viewer: &Viewer, request: &Request, stream: Option<&TcpStream>) -> Reply {
    if request.file_id.is_some() {
        return text_reply(
            400,
            Some("header"),
            "a series window request names its images in the body",
        );
    }
    let Some(images) = parse_series_lines(&request.body) else {
        return text_reply(400, Some("header"), "the series list is not usable");
    };
    // At most `SERIES_ROUNDS` rounds at once, so their pools are F-216's
    // `P * 4 MiB` term. One beyond waits, and only a client that has gone
    // is answered busy.
    let mut live = || stream.is_none_or(peer_open);
    let Some(_round) = viewer.acquire_round(&mut live) else {
        return busy_reply();
    };
    let made = series_window(
        &images,
        |id, frame| !matches!(viewer.preview_source(id, frame), PreviewSource::Gone),
        |id, frame, pool| fold_for_window(viewer, id, frame, pool, stream),
    );
    match made {
        Ok(made) => {
            let basis = match made.window.basis {
                AutoWindowBasis::Percentile => "percentile",
                AutoWindowBasis::Constant => "constant",
                AutoWindowBasis::Background => "background",
            };
            let body = format!(
                "{{\"center\":\"{}\",\"width\":\"{}\",\"function\":\"LINEAR_EXACT\",\"basis\":\"{basis}\",\"sampled\":{},\"skipped\":{},\"counted\":{}}}",
                made.window.center,
                made.window.width,
                made.sampled,
                made.skipped,
                made.window.counted,
            );
            bare(200, "application/json; charset=utf-8", body.into_bytes())
        }
        Err(SeriesRefusal::Gone(ids)) => {
            // Every gone id at once, so one round of posts covers them all.
            let listed: Vec<String> = ids
                .iter()
                .map(|id| format!("\"{}\"", id.header_value()))
                .collect();
            let body = format!("{{\"gone\":[{}]}}", listed.join(","));
            let mut reply = bare(410, "application/json; charset=utf-8", body.into_bytes());
            reply.error = Some("file-gone");
            reply
        }
        Err(SeriesRefusal::Busy) => busy_reply(),
        Err(SeriesRefusal::Nothing) => text_reply(
            400,
            Some("window"),
            "no sampled image of the series stores no window, so each uses its own",
        ),
    }
}

/// Every line of `body` as `<id> <frame>`, or `- <frame>` for an image the
/// page cannot offer, such as a file changed on disk, which is skipped when
/// sampled. `None` when the body is empty, a line is neither, or there are
/// more than [`SERIES_LINES`]. One final LF is allowed.
fn parse_series_lines(body: &[u8]) -> Option<Vec<(Option<FileId>, u32)>> {
    let text = std::str::from_utf8(body).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    if text.is_empty() {
        return None;
    }
    let mut images = Vec::new();
    for line in text.split('\n') {
        if images.len() == SERIES_LINES {
            return None;
        }
        let (id, frame) = line.split_once(' ')?;
        // Digits only. `parse` alone would also take a leading `+`.
        if frame.is_empty() || !frame.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let id = if id == "-" {
            None
        } else {
            Some(FileId::parse(id)?)
        };
        images.push((id, frame.parse::<u32>().ok()?));
    }
    Some(images)
}

/// Every line of `body` as an id, or `None` when one line is not an id or
/// there are more than [`FORGET_LINES`]. An empty body names no id.
fn parse_forget_ids(body: &[u8]) -> Option<Vec<FileId>> {
    if body.is_empty() {
        return Some(Vec::new());
    }
    let text = std::str::from_utf8(body).ok()?;
    let mut ids = Vec::new();
    for line in text.split('\n') {
        if ids.len() == FORGET_LINES {
            return None;
        }
        ids.push(FileId::parse(line)?);
    }
    Some(ids)
}

fn reconstruction_busy_reply() -> Reply {
    text_reply(
        503,
        Some("reconstruction-busy"),
        "all JPEG XL reconstruction workspaces are in use",
    )
}

fn preview_decode_reply(refusal: PreviewDecodeRefusal) -> Reply {
    match refusal {
        PreviewDecodeRefusal::Preview(error) => error_reply(error),
        PreviewDecodeRefusal::ReconstructionBusy => reconstruction_busy_reply(),
    }
}

fn presentation_error(code: &'static str) -> Reply {
    text_reply(400, Some(code), "the presentation state was refused")
}

/// Three little-endian u32 fields, the source Part 10 object and either a
/// presentation state object or the parameters for a new one.
fn presentation_inputs(body: &[u8], state_cap: usize) -> Result<(&[u8], &[u8], u32), &'static str> {
    const HEADER: usize = 12;
    const BAD: &str = "presentation-state-envelope";
    let word = |at: usize| {
        body.get(at..at + 4)
            .and_then(|raw| <[u8; 4]>::try_from(raw).ok())
            .map(u32::from_le_bytes)
    };
    let source_len = word(0)
        .and_then(|len| usize::try_from(len).ok())
        .ok_or(BAD)?;
    let state_len = word(4)
        .and_then(|len| usize::try_from(len).ok())
        .ok_or(BAD)?;
    let frame = word(8).ok_or(BAD)?;
    if state_len > state_cap {
        return Err("presentation-state-size");
    }
    let total = HEADER
        .checked_add(source_len)
        .and_then(|len| len.checked_add(state_len))
        .ok_or(BAD)?;
    if source_len == 0 || state_len == 0 || body.len() != total {
        return Err(BAD);
    }
    let (source, state) = body
        .get(HEADER..)
        .and_then(|rest| rest.split_at_checked(source_len))
        .ok_or(BAD)?;
    Ok((source, state, frame))
}

fn presentation_route(
    viewer: &Viewer,
    request: Request,
    stream: Option<&TcpStream>,
    charge: &BodyCharge<'_>,
) -> Reply {
    let export = request.path == "/presentation-state/export";
    let cap = if export { 1024 } else { PRESENTATION_STATE_CAP };
    if let Err(reason) = presentation_inputs(&request.body, cap) {
        retire_request_body(charge, request.body);
        return presentation_error(reason);
    }
    let mut live = || stream.is_none_or(peer_open);
    let Some(permit) = viewer.acquire_decode(None, &mut live) else {
        retire_request_body(charge, request.body);
        return busy_reply();
    };
    let inflight = viewer.inflight_counter();
    let Some((reply, body)) = permit.call(move || {
        let result = if export {
            presentation_export_reply(&request.body, cap)
        } else {
            presentation_reply(&request.body, inflight)
        };
        (result, request.body)
    }) else {
        return busy_reply();
    };
    retire_request_body(charge, body);
    match reply {
        Ok(reply) => reply,
        Err(reason) => presentation_error(reason),
    }
}

fn presentation_export_reply(body: &[u8], cap: usize) -> Result<Reply, &'static str> {
    let (source, settings, frame) = presentation_inputs(body, cap)?;
    let settings: PresentationExport =
        serde_json::from_slice(settings).map_err(|_| "presentation-state-envelope")?;
    let output = export_grayscale_presentation(source, frame, &settings)?;
    Ok(bare(200, "application/dicom", output))
}

fn presentation_reply(
    body: &[u8],
    inflight: std::sync::Arc<std::sync::atomic::AtomicUsize>,
) -> Result<Reply, &'static str> {
    use ocelli_dicom::{
        ParseError, ParseLimits, PresentationGraphic, parse_part10_with_limits,
        read_grayscale_presentation_state,
    };
    const SIZE: &str = "presentation-state-size";
    let (source, document, frame) = presentation_inputs(body, PRESENTATION_STATE_CAP)?;
    let parsed = parse_part10_with_limits(
        document,
        &ParseLimits {
            decoded_dataset_max: PRESENTATION_STATE_CAP,
        },
    )
    .map_err(|error| match error {
        ParseError::SizeLimit => SIZE,
        _ => "presentation-state-part10",
    })?;
    let state = read_grayscale_presentation_state(&parsed).map_err(|error| error.code())?;
    // The overlay travels in the reply body, never in a header. Rust checked
    // these patient-image pixel-edge coordinates against the exact source.
    let points = state
        .graphics()
        .iter()
        .map(|graphic| match graphic {
            PresentationGraphic::Polyline(points) => points.len(),
            _ => 1,
        })
        .sum::<usize>();
    if points > 32_768 {
        return Err(SIZE);
    }
    let drawn = render_grayscale_presentation(source, frame, &state)?;
    let graphics: Vec<_> = state
        .graphics()
        .iter()
        .map(|graphic| match graphic {
            PresentationGraphic::Point(point) => serde_json::json!(["point", point]),
            PresentationGraphic::Polyline(points) => serde_json::json!(["polyline", points]),
            PresentationGraphic::Text {
                anchor,
                anchor_visible,
                text,
            } => serde_json::json!(["text", anchor, anchor_visible, text]),
        })
        .collect();
    let overlay = serde_json::to_vec(&serde_json::json!({
        "offset": [drawn.area.column, drawn.area.row],
        "spacing": drawn.area.spacing,
        "pixelAspectRatio": state.pixel_aspect_ratio(),
        "graphics": graphics,
    }))
    .map_err(|_| SIZE)?;
    if overlay.len() > PRESENTATION_OVERLAY_CAP {
        return Err(SIZE);
    }

    let mut reply = from_preview_with_source(Ok(drawn.preview), Some(drawn.source));
    let overlay_size = u32::try_from(overlay.len()).map_err(|_| SIZE)?;
    let extra = overlay.len() + size_of::<u32>();
    reply.body.try_reserve_exact(extra).map_err(|_| SIZE)?;
    let charge = InflightCharge::new(inflight, reply.body.capacity()).map_err(|_| SIZE)?;
    reply.body.extend_from_slice(&overlay);
    reply.body.extend_from_slice(&overlay_size.to_le_bytes());
    reply.owner = Some(Box::new(ReplyOwner::Body { _charge: charge }));
    Ok(reply)
}

/// Assemble one display reply, F-246. The preview carries the target extent
/// in its width and height and the source extent beside it.
fn from_display_preview(result: Result<DisplayPreview, PreviewDecodeRefusal>) -> Reply {
    match result {
        Ok(drawn) => from_preview_with_source(Ok(drawn.preview), Some(drawn.source)),
        Err(error) => preview_decode_reply(error),
    }
}

fn from_preview_with_source(
    result: Result<Preview, PreviewError>,
    source: Option<[u32; 2]>,
) -> Reply {
    match result {
        Ok(preview) => {
            let corners = preview
                .facts
                .corners
                .unwrap_or_else(|| Box::new(CornerTokens::empty()));
            Reply {
                status: 200,
                content_type: "application/octet-stream",
                error: None,
                grey: Some(Box::new(Grey {
                    width: preview.width,
                    height: preview.height,
                    source,
                    frames: preview.frames,
                    auto: preview.auto.token(),
                    filter: preview.filter,
                    shown_frame: preview.frame,
                    window_center: preview.window_center,
                    window_width: preview.window_width,
                    window_function: preview.window_function,
                    inverted: preview.inverted,
                    row_spacing: preview.facts.row_spacing,
                    column_spacing: preview.facts.column_spacing,
                    spacing_source: preview.facts.spacing_source,
                    pixel_aspect_ratio: preview.facts.pixel_aspect_ratio,
                    edge_left: preview.facts.edge_left,
                    edge_right: preview.facts.edge_right,
                    edge_top: preview.facts.edge_top,
                    edge_bottom: preview.facts.edge_bottom,
                    edge_source: preview.facts.edge_source,
                    slice_thickness: corners.slice_thickness,
                    kvp: corners.kvp,
                    exposure_mas: corners.exposure_mas,
                    exposure_source: corners.exposure_source,
                    repetition_time: corners.repetition_time,
                    echo_time: corners.echo_time,
                    calibration_source: preview.calibration_source,
                    calibration_mm: preview.calibration_mm,
                    window_index: preview.window_index,
                    window_count: preview.window_count,
                    channels: preview.channels,
                    palette_fallback: preview.palette_fallback,
                    icc: preview.icc,
                    overlay_bits: preview.overlay_bits,
                    shutter_state: preview.shutter_state,
                })),
                body: preview.grey,
                source: None,
                file_id: None,
                held_flag: None,
                html_page: None,
                worker_policy: false,
                statistics_provider: None,
                owner: None,
            }
        }
        Err(error) => error_reply(error),
    }
}

fn error_reply(error: PreviewError) -> Reply {
    let message = error.to_string();
    let status = if error == PreviewError::VideoFrameRequired {
        409
    } else {
        400
    };
    text_reply(status, Some(error.code()), &message)
}

fn gone() -> Reply {
    text_reply(
        410,
        Some("file-gone"),
        "the file is no longer held by this process",
    )
}

fn json_or_error(result: Result<String, PreviewError>) -> Reply {
    match result {
        Ok(json) => bare(200, "application/json; charset=utf-8", json.into_bytes()),
        Err(error) => error_reply(error),
    }
}

fn bare(status: u16, content_type: &'static str, body: Vec<u8>) -> Reply {
    Reply {
        status,
        content_type,
        error: None,
        grey: None,
        body,
        source: None,
        file_id: None,
        held_flag: None,
        html_page: None,
        worker_policy: false,
        statistics_provider: None,
        owner: None,
    }
}

/// A library reply whose body is the shared immutable bytes the cache holds
/// for its file. The reply borrows those bytes for the write instead of
/// copying them per request. A first read copies the file once, into the
/// cache's own allocation, and a revalidated read replaces that entry.
fn shared(status: u16, content_type: &'static str, body: std::sync::Arc<[u8]>) -> Reply {
    Reply {
        status,
        content_type,
        error: None,
        grey: None,
        body: Vec::new(),
        source: None,
        file_id: None,
        held_flag: None,
        html_page: None,
        worker_policy: false,
        statistics_provider: None,
        owner: Some(Box::new(ReplyOwner::Library(body))),
    }
}

fn text_reply(status: u16, error: Option<&'static str>, message: &str) -> Reply {
    let mut reply = bare(
        status,
        "text/plain; charset=utf-8",
        message.as_bytes().to_vec(),
    );
    reply.error = error;
    reply
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        410 => "Gone",
        503 => "Service Unavailable",
        _ => "Error",
    }
}

fn format_window(value: f32) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let nearest = value.round();
    let delta = (value - nearest).abs();
    if value.to_bits() == nearest.to_bits() || delta.to_bits() == 0.0_f32.to_bits() {
        format!("{nearest:.0}")
    } else {
        format!("{value}")
    }
}

fn log_phases() {
    let phase = phases();
    if phase.pixels == 0 {
        return;
    }
    eprintln!(
        "profile lookup_us={} unpack_us={} chain_us={} voi_us={} grey_us={} fused_us={} write_us={} pixels={}",
        phase.lookup_us,
        phase.unpack_us,
        phase.chain_us,
        phase.voi_us,
        phase.grey_us,
        phase.fused_us,
        phase.write_us,
        phase.pixels,
    );
}

/// The most bytes one send is given.
const WRITE_CHUNK: usize = 16 * 1024;

/// A socket writer whose whole reply must be written by one deadline.
///
/// A socket's write timeout bounds one send only while it makes no progress.
/// A send that moves bytes before it times out returns them, and the next
/// send starts a new timeout, so a client that never reads could hold a reply
/// for several timeouts. Each send here gets only the time left, and at most
/// [`WRITE_CHUNK`] bytes.
struct DeadlineWriter<'a> {
    stream: &'a mut TcpStream,
    deadline: Instant,
}

impl DeadlineWriter<'_> {
    fn apply_remaining_timeout(&self) -> std::io::Result<()> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "the reply was not written by its deadline",
            ));
        }
        self.stream.set_write_timeout(Some(left))
    }

    /// Send a small file-inspection reply without copying its header or body.
    fn write_small_reply(&mut self, header: &[u8], body: &[u8]) -> std::io::Result<()> {
        debug_assert!(header.len().saturating_add(body.len()) <= WRITE_CHUNK);
        let mut parts = [IoSlice::new(header), IoSlice::new(body)];
        let mut remaining = parts.as_mut_slice();
        while !remaining.is_empty() {
            self.apply_remaining_timeout()?;
            match self.stream.write_vectored(remaining) {
                Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
                Ok(written) => IoSlice::advance_slices(&mut remaining, written),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

impl Write for DeadlineWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.apply_remaining_timeout()?;
        // A send that keeps moving bytes keeps its timeout alive, so one
        // large send can outlive the deadline. A bounded send cannot.
        let chunk = bytes.get(..bytes.len().min(WRITE_CHUNK)).unwrap_or(bytes);
        self.stream.write(chunk)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

/// Write one reply, all of it within [`WRITE_TIMEOUT`].
fn write_reply(
    stream: &mut TcpStream,
    reply: &Reply,
    keep_alive: bool,
    policy: Option<&str>,
) -> std::io::Result<()> {
    write_reply_by(
        stream,
        reply,
        keep_alive,
        policy,
        Instant::now() + WRITE_TIMEOUT,
    )
}

fn write_reply_by(
    stream: &mut TcpStream,
    reply: &Reply,
    keep_alive: bool,
    policy: Option<&str>,
    deadline: Instant,
) -> std::io::Result<()> {
    let mut stream = DeadlineWriter { stream, deadline };
    let connection = if keep_alive { "keep-alive" } else { "close" };
    let mut head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {len}\r\nCache-Control: no-store\r\nConnection: {connection}\r\n",
        status = reply.status,
        reason = reason(reply.status),
        ctype = reply.content_type,
        len = reply.bytes().len(),
    );
    if let Some(page) = reply.html_page {
        head.push_str("Content-Security-Policy: ");
        if let (HtmlPage::Image, Some(p)) = (page, policy) {
            head.push_str(p);
        } else if page == HtmlPage::Image {
            head.push_str(crate::csp::document_page_policy(served_page_source(page)));
        } else {
            head.push_str(crate::csp::page_policy(served_page_source(page)));
        }
        head.push_str("\r\n");
    }
    if reply.worker_policy {
        head.push_str("Content-Security-Policy: ");
        head.push_str(crate::csp::worker_policy());
        head.push_str("\r\n");
    }
    if let Some(code) = reply.error {
        head.push_str("X-Ocelli-Error: ");
        head.push_str(code);
        head.push_str("\r\n");
    }
    if let Some(ReplyOwner::SegExport {
        skipped, mapping, ..
    }) = reply.owner.as_deref()
    {
        head.push_str("X-Ocelli-Seg-Skipped: ");
        head.push_str(skipped);
        head.push_str("\r\nX-Ocelli-Seg-Map: ");
        head.push_str(mapping);
        head.push_str("\r\n");
    }
    if let Some(ReplyOwner::UnsupportedMatrix(matrix)) = reply.owner.as_deref() {
        head.push_str("X-Ocelli-Video-Matrix: ");
        head.push_str(&matrix.to_string());
        head.push_str("\r\n");
    }
    if let Some(ReplyOwner::Mpeg2Reason(reason)) = reply.owner.as_deref() {
        // A name this build wrote, never stream bytes. Anything that is not
        // printable ASCII is not sent, so no header can be split.
        if reason
            .bytes()
            .all(|byte| byte == b' ' || byte.is_ascii_graphic())
        {
            head.push_str("X-Ocelli-Video-Reason: ");
            head.push_str(reason);
            head.push_str("\r\n");
        }
    }
    if let Some(provider) = reply.statistics_provider {
        head.push_str("X-Ocelli-Statistics-Provider: ");
        head.push_str(provider.label());
        head.push_str("\r\n");
    }
    if let Some(source) = reply.source {
        head.push_str("X-Ocelli-Source: ");
        head.push_str(source);
        head.push_str("\r\n");
    }
    if let Some(id) = &reply.file_id {
        head.push_str("X-Ocelli-File: ");
        head.push_str(id);
        head.push_str("\r\n");
    }
    if let Some(flag) = reply.held_flag {
        head.push_str("X-Ocelli-Held: ");
        head.push_str(&flag.to_string());
        head.push_str("\r\n");
    }
    if let Some(ReplyOwner::Stream(source)) = reply.owner.as_deref() {
        head.push_str("X-Ocelli-Video-Uid: ");
        head.push_str(source.uid());
        head.push_str("\r\nX-Ocelli-Video-Bits-Stored: ");
        head.push_str(&source.bits_stored().to_string());
        head.push_str("\r\n");
    }
    if let Some(grey) = reply.grey.as_deref() {
        head.push_str(&format!(
            "X-Ocelli-Channels: {}\r\nX-Ocelli-Palette-Fallback: {}\r\nX-Ocelli-ICC: {}\r\n",
            grey.channels,
            u8::from(grey.palette_fallback),
            u8::from(grey.icc)
        ));
        let auto = grey.auto;
        let center = format_window(grey.window_center);
        let width = format_window(grey.window_width);
        let flag = u8::from(grey.inverted);
        head.push_str(&format!(
            "X-Ocelli-Width: {width_px}\r\nX-Ocelli-Height: {height}\r\n",
            width_px = grey.width,
            height = grey.height,
        ));
        // F-246. A display reply carries its source extent beside the
        // target extent, so the page never mistakes the target for the
        // stored image. Source-size replies write neither header.
        if let Some([source_width, source_height]) = grey.source {
            head.push_str(&format!(
                "X-Ocelli-Source-Width: {source_width}\r\nX-Ocelli-Source-Height: {source_height}\r\n"
            ));
        }
        head.push_str(&format!(
            "X-Ocelli-Frames: {frames}\r\nX-Ocelli-Auto-Window: {auto}\r\nX-Ocelli-Frame: {frame}\r\nX-Ocelli-Window-Center: {center}\r\nX-Ocelli-Window-Width: {width}\r\nX-Ocelli-Window-Function: {function}\r\nX-Ocelli-Invert: {flag}\r\n",
            frames = grey.frames,
            frame = grey.shown_frame,
            function = grey.window_function,
        ));
        if let Some(filter) = grey.filter {
            use ocelli_compute::FilterKind;
            let kind = match filter.kind() {
                FilterKind::Denoise => "denoise",
                FilterKind::Smooth => "smooth",
                FilterKind::Sharpen => "sharpen",
                FilterKind::Gradient => "gradient",
            };
            head.push_str(&format!(
                "X-Ocelli-Filter: {kind}:{}\r\n",
                filter.strength()
            ));
        }
        if let Some(row) = &grey.row_spacing {
            head.push_str("X-Ocelli-Row-Spacing: ");
            head.push_str(row);
            head.push_str("\r\n");
        }
        if let Some(column) = &grey.column_spacing {
            head.push_str("X-Ocelli-Column-Spacing: ");
            head.push_str(column);
            head.push_str("\r\n");
        }
        if let Some([row, column]) = grey.pixel_aspect_ratio {
            head.push_str(&format!("X-Ocelli-Pixel-Aspect-Ratio: {row}:{column}\r\n"));
        }
        head.push_str("X-Ocelli-Spacing-Source: ");
        head.push_str(grey.spacing_source);
        head.push_str("\r\n");
        head.push_str("X-Ocelli-Edge-Left: ");
        head.push_str(&grey.edge_left);
        head.push_str("\r\nX-Ocelli-Edge-Right: ");
        head.push_str(&grey.edge_right);
        head.push_str("\r\nX-Ocelli-Edge-Top: ");
        head.push_str(&grey.edge_top);
        head.push_str("\r\nX-Ocelli-Edge-Bottom: ");
        head.push_str(&grey.edge_bottom);
        head.push_str("\r\nX-Ocelli-Edge-Source: ");
        head.push_str(grey.edge_source);
        // F-267. The five value headers carry validated JSON number tokens,
        // so none can carry a newline. The source header is written always,
        // as `X-Ocelli-Spacing-Source` is, with one of four fixed values.
        if let Some(token) = &grey.slice_thickness {
            head.push_str("\r\nX-Ocelli-Slice-Thickness: ");
            head.push_str(token);
        }
        if let Some(token) = &grey.kvp {
            head.push_str("\r\nX-Ocelli-Kvp: ");
            head.push_str(token);
        }
        if let Some(token) = &grey.exposure_mas {
            head.push_str("\r\nX-Ocelli-Exposure-Mas: ");
            head.push_str(token);
        }
        if let Some(token) = &grey.repetition_time {
            head.push_str("\r\nX-Ocelli-Repetition-Time: ");
            head.push_str(token);
        }
        if let Some(token) = &grey.echo_time {
            head.push_str("\r\nX-Ocelli-Echo-Time: ");
            head.push_str(token);
        }
        head.push_str("\r\nX-Ocelli-Exposure-Source: ");
        head.push_str(grey.exposure_source);
        head.push_str("\r\nX-Ocelli-Calibration-Source: ");
        head.push_str(grey.calibration_source);
        head.push_str("\r\n");
        // Empty for a preset, a numeric window or an automatic window.
        head.push_str("X-Ocelli-Window-Index: ");
        if let Some(index) = grey.window_index {
            head.push_str(&index.to_string());
        }
        head.push_str(&format!(
            "\r\nX-Ocelli-Window-Count: {}\r\n",
            grey.window_count
        ));
        // `Display` for `f64` never uses an exponent, as `/measure` writes it.
        if let Some((row, column)) = grey.calibration_mm {
            head.push_str(&format!(
                "X-Ocelli-Calibration-Row: {row}\r\nX-Ocelli-Calibration-Column: {column}\r\n"
            ));
        }
        // F-247. The drawn frame's mask outcome. A refusal names its token,
        // so the page's notice can repeat it.
        head.push_str("X-Ocelli-Overlay-Bits: ");
        head.push_str(&grey.overlay_bits.to_string());
        head.push_str("\r\nX-Ocelli-Shutter: ");
        match grey.shutter_state {
            ShutterState::Refused(token) => {
                head.push_str("refused-");
                head.push_str(token);
            }
            state => head.push_str(state.token()),
        }
        head.push_str("\r\n");
    }
    head.push_str("\r\n");
    let body = reply.bytes();
    // Only successful file inspection replies carry a held flag.
    if reply.status == 200
        && reply.held_flag.is_some()
        && head.len().saturating_add(body.len()) <= WRITE_CHUNK
    {
        return stream.write_small_reply(head.as_bytes(), body);
    }
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

fn read_header_bytes(stream: &mut TcpStream, pending: &mut Vec<u8>) -> Result<usize, ReadStop> {
    read_header_bytes_after(stream, pending, 0, None)
}

fn read_header_bytes_after(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    handled: usize,
    mut charge: Option<&mut InflightCharge>,
) -> Result<usize, ReadStop> {
    let native_first_line = |pending: &[u8]| -> bool {
        let limit = match pending.iter().position(|&b| b == b'\r' || b == b'\n') {
            Some(pos) => pos,
            None => pending.len(),
        };
        let Some(line_bytes) = pending.get(..limit) else {
            return false;
        };
        let Ok(line) = std::str::from_utf8(line_bytes) else {
            return false;
        };
        native_dicweb_post(line)
    };
    let mut chunk = [0_u8; 8192];
    loop {
        if let Some(end) = header_end_at(pending) {
            if end > HEADER_CAP && native_first_line(pending) {
                pending.clear();
                return Err(ReadStop::Reply(dicweb_refusal_reply(
                    DicwebRefusal::InvalidRequest,
                )));
            }
            return Ok(end);
        }
        if pending.len() > HEADER_CAP {
            if native_first_line(pending) {
                pending.clear();
                return Err(ReadStop::Reply(dicweb_refusal_reply(
                    DicwebRefusal::InvalidRequest,
                )));
            }
            pending.clear();
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("header"),
                "the preview request header is too large",
            )));
        }
        let n = stream.read(&mut chunk).map_err(ReadStop::Io)?;
        if n == 0 {
            if pending.is_empty() && handled > 0 {
                return Err(ReadStop::CleanClose);
            }
            return Err(ReadStop::Io(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "closed",
            )));
        }
        let Some(got) = chunk.get(..n) else {
            return Err(ReadStop::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "read",
            )));
        };
        pending.extend_from_slice(got);
        let first_end = pending
            .iter()
            .position(|byte| *byte == b'\r' || *byte == b'\n')
            .unwrap_or(pending.len());
        let is_video = pending
            .get(..first_end)
            .and_then(|line| std::str::from_utf8(line).ok())
            .and_then(video_upload::route)
            .is_some();
        if is_video && let Some(charge) = &mut charge {
            charge
                .resize(pending.capacity())
                .map_err(|_| ReadStop::Reply(video_refusal(video_upload::BUSY)))?;
        }
    }
}

struct PendingRead {
    bytes: Vec<u8>,
    charge: InflightCharge,
}

#[cfg(test)]
fn read_request(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    handled: usize,
    viewer: &Viewer,
) -> Result<Request, ReadStop> {
    let mut charge = InflightCharge::empty(viewer.inflight_counter());
    read_request_charged(stream, pending, handled, viewer, &mut charge)
}

fn read_request_charged(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    handled: usize,
    viewer: &Viewer,
    pending_charge: &mut InflightCharge,
) -> Result<Request, ReadStop> {
    if pending.is_empty() && pending_charge.bytes() > 0 {
        *pending = Vec::new();
        pending_charge
            .resize(0)
            .map_err(|_| ReadStop::Reply(video_refusal(video_upload::BUSY)))?;
    }
    let header_end = read_header_bytes_after(stream, pending, handled, Some(pending_charge))?;
    let native;
    let header = {
        let Some(header_bytes) = pending.get(..header_end) else {
            return Err(ReadStop::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "header",
            )));
        };
        if let Some(line_end) = header_bytes.windows(2).position(|w| w == b"\r\n") {
            native = header_bytes
                .get(..line_end)
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .map(native_dicweb_post)
                .unwrap_or(false);
        } else {
            native = std::str::from_utf8(header_bytes)
                .map(native_dicweb_post)
                .unwrap_or(false);
        }
        match std::str::from_utf8(header_bytes) {
            Ok(text) => text.to_owned(),
            Err(_) if native => {
                return Err(ReadStop::Reply(dicweb_refusal_reply(
                    DicwebRefusal::InvalidRequest,
                )));
            }
            Err(_) => {
                return Err(ReadStop::Reply(text_reply(
                    400,
                    Some("header"),
                    "the preview request header is not text",
                )));
            }
        }
    };
    if video_upload::route(&header).is_some() {
        pending_charge
            .resize(pending.capacity())
            .map_err(|_| ReadStop::Reply(video_refusal(video_upload::BUSY)))?;
        if header_end > HEADER_CAP {
            return Err(ReadStop::Reply(video_refusal(video_upload::INVALID)));
        }
        let headers =
            video_upload::parse(&header).map_err(|error| ReadStop::Reply(video_refusal(error)))?;
        let close = headers.close;
        let reply = native_video_route(stream, pending, header_end, viewer, &headers)
            .map_err(|error| ReadStop::Reply(video_refusal(error)))?;
        return Ok(Request {
            method: "POST".into(),
            path: String::new(),
            body: Vec::new(),
            frame: FrameRequest::default(),
            file_id: None,
            display: DisplayHeaders::default(),
            page: None,
            compare_hold: None,
            points: PointsHeader::Absent,
            shape: None,
            region: None,
            dicweb: None,
            slide_media: None,
            video_reply: Some(reply),
            close,
            body_charge: 0,
            body_counted: false,
            body_slot: None,
        });
    }
    let parsed = match parse_header(&header) {
        Ok(parsed) => parsed,
        Err(reply) => {
            if native_dicweb_post(&header) {
                return Err(ReadStop::Reply(dicweb_refusal_reply(
                    DicwebRefusal::InvalidRequest,
                )));
            }
            return Err(ReadStop::Reply(reply));
        }
    };
    let declared = match parsed.length {
        Some(value)
            if parsed.path.starts_with("/study-result/")
                && value > crate::study_results::BODY_LIMIT =>
        {
            return Err(ReadStop::Reply(text_reply(
                413,
                Some("study-result-budget"),
                "The study result request exceeds its allowance.",
            )));
        }
        Some(value)
            if parsed.method == "POST"
                && parsed.path == "/dicweb/qido"
                && value > DICWEB_QIDO_BODY_CAP =>
        {
            return Err(ReadStop::Reply(bare(
                413,
                "application/json",
                br#"{"code":"AllocationRefused"}"#.to_vec(),
            )));
        }
        Some(value)
            if parsed.method == "POST"
                && parsed.path == "/dicweb/instance"
                && value > DICWEB_INSTANCE_BODY_CAP =>
        {
            return Err(ReadStop::Reply(bare(
                413,
                "application/json",
                br#"{"code":"AllocationRefused"}"#.to_vec(),
            )));
        }
        Some(value) if parsed.display.acquired_seg.is_some() && value > 0 => {
            return Err(ReadStop::Reply(acquired_seg_refusal(
                NativeSegError::Request,
            )));
        }
        Some(value)
            if (parsed.path == "/seg-edit" || parsed.path == "/seg-export")
                && value > crate::seg_edit::REQUEST_MAX =>
        {
            return Err(ReadStop::Reply(seg_edit_refusal(
                crate::seg_edit::EditError::Budget,
            )));
        }
        Some(value) if parsed.display.seg_edit.is_some() && value > 0 => {
            return Err(ReadStop::Reply(seg_edit_refusal(
                crate::seg_edit::EditError::Request,
            )));
        }
        Some(value) if parsed.path == "/overlay/acquired" && value > segmentation::ACTION_MAX => {
            return Err(ReadStop::Reply(acquired_seg_refusal(
                NativeSegError::Budget,
            )));
        }
        Some(value) if parsed.path == "/link" && value > LINK_BODY_CAP => {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("link"),
                "the link request is too large",
            )));
        }
        Some(value)
            if parsed.path == "/time-groups"
                && value > crate::time_groups::TIME_GROUPS_BODY_CAP =>
        {
            return Err(ReadStop::Reply(text_reply(
                413,
                Some("time-groups-too-large"),
                "the time group request is too large",
            )));
        }
        Some(value) if parsed.path == "/cursor" && value > CURSOR_BODY_CAP => {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("cursor"),
                "the cursor request is too large",
            )));
        }
        Some(value) if parsed.path == "/forget" && value > FORGET_BODY_CAP => {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("forget"),
                "the forget list is too long",
            )));
        }
        Some(value) if parsed.path == "/series-window" && value > SERIES_BODY_CAP => {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("header"),
                "the series list is too long",
            )));
        }
        Some(value)
            if (parsed.path == "/measure" || parsed.path == "/histogram")
                && value > MEASURE_BODY_CAP =>
        {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("points"),
                "the point list is not usable",
            )));
        }
        Some(value)
            if parsed.path.starts_with("/slide/") && value > slide_body_cap(&parsed.path) =>
        {
            return Err(ReadStop::Reply(slide_refusal(crate::slide::Error::Budget)));
        }
        Some(value)
            if parsed.path == "/annotation-correlation" && value > crate::correlation::BODY_CAP =>
        {
            return Err(ReadStop::Reply(text_reply(
                413,
                Some("correlation-budget"),
                "The correspondence request is too large.",
            )));
        }
        Some(value) if parsed.path == "/viewport-scene" && value > SCENE_BODY_CAP => {
            return Err(ReadStop::Reply(text_reply(
                413,
                Some("scene-budget"),
                "The viewport layout request is too large.",
            )));
        }
        Some(value) if value > BODY_CAP => {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("body"),
                "the preview request is too large",
            )));
        }
        Some(value) => value,
        None if native => {
            return Err(ReadStop::Reply(dicweb_refusal_reply(
                DicwebRefusal::InvalidRequest,
            )));
        }
        None if parsed.method == "POST" => {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("length"),
                "the preview request has no length",
            )));
        }
        None => 0,
    };
    let dicweb = if parsed.method == "POST"
        && (parsed.path == "/dicweb/qido" || parsed.path == "/dicweb/instance")
    {
        match parse_dicweb_headers(&parsed.path, &header) {
            Ok(typed) => Some(typed),
            Err(error) => return Err(ReadStop::Reply(dicweb_refusal_reply(error))),
        }
    } else {
        None
    };
    let slide_media = if parsed.method == "POST"
        && [
            "/slide/frame/",
            "/slide/profile/",
            "/slide/blend-input/",
            "/slide/blend-profile/",
        ]
        .iter()
        .any(|prefix| parsed.path.starts_with(prefix))
    {
        let mut values = header.split("\r\n").skip(1).filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-type")
                .then(|| value.trim())
        });
        match (values.next(), values.next()) {
            (Some(value), None) if value.len() <= 512 => Some(value.to_owned()),
            _ => return Err(ReadStop::Reply(slide_refusal(crate::slide::Error::Invalid))),
        }
    } else {
        None
    };
    let mut entered = 0_usize;
    let mut counted = false;
    let mut body_slot = None;
    let filled = if viewer.schedules() && declared > 0 {
        read_pooled_body(stream, pending, header_end, declared, viewer)
    } else {
        fill_body(stream, pending, header_end, declared, |need| {
            let body = begin_body(viewer, need);
            entered = body.capacity();
            if need > 0 {
                viewer.enter_body();
                counted = true;
            }
            body
        })
        .map(|body| (body, None))
    };
    let (body, pooled) = match filled {
        Ok(pair) => pair,
        Err(stop) => {
            viewer.leave_inflight(entered);
            if counted {
                viewer.leave_body();
            }
            let stop = match (stop, native) {
                (ReadStop::Reply(reply), true) => {
                    if reply.status == 503 {
                        ReadStop::Reply(dicweb_refusal_reply(DicwebRefusal::HttpStatus))
                    } else if reply.status == 413 || reply.error == Some("body") {
                        ReadStop::Reply(dicweb_refusal_reply(DicwebRefusal::AllocationRefused))
                    } else {
                        ReadStop::Reply(dicweb_refusal_reply(DicwebRefusal::InvalidRequest))
                    }
                }
                (stop, _) => stop,
            };
            return Err(stop);
        }
    };
    if pooled.is_some() {
        entered = body.capacity();
        body_slot = pooled;
    }
    let final_charge = body.capacity();
    if final_charge > entered {
        viewer.enter_inflight(final_charge - entered);
    } else if final_charge < entered {
        viewer.leave_inflight(entered - final_charge);
    }
    if pending_charge.bytes() > 0 {
        if pending.is_empty() {
            *pending = Vec::new();
        }
        pending_charge
            .resize(pending.capacity())
            .map_err(|_| ReadStop::Reply(video_refusal(video_upload::BUSY)))?;
    }
    Ok(Request {
        method: parsed.method,
        path: parsed.path,
        body,
        frame: parsed.frame,
        file_id: parsed.file_id,
        display: parsed.display,
        page: parsed.page,
        compare_hold: parsed.compare_hold,
        points: parsed.points,
        shape: parsed.shape,
        region: parsed.region,
        dicweb,
        slide_media,
        video_reply: None,
        close: parsed.close,
        body_charge: final_charge,
        body_counted: counted,
        body_slot,
    })
}

fn video_refusal(error: video_upload::Refusal) -> Reply {
    let mut reply = if let Some(matrix) = error.matrix {
        text_reply(
            error.status,
            Some(error.code),
            &format!("matrix_coefficients {matrix} is unsupported"),
        )
    } else {
        text_reply(
            error.status,
            Some(error.code),
            "the folder video request was refused",
        )
    };
    reply.owner = error
        .matrix
        .map(|value| Box::new(ReplyOwner::UnsupportedMatrix(value)))
        .or_else(|| {
            error
                .reason
                .map(|reason| Box::new(ReplyOwner::Mpeg2Reason(reason)))
        });
    reply
}

fn video_json(viewer: &Viewer, value: &serde_json::Value) -> Result<Reply, video_upload::Refusal> {
    let mut output = OwnedBuffer::new(0, viewer.inflight_counter())?;
    serde_json::to_writer(&mut output, value).map_err(|_| video_upload::BUSY)?;
    let mut reply = bare(200, "application/json", output.value);
    reply.owner = Some(Box::new(ReplyOwner::Body {
        _charge: output.charge,
    }));
    Ok(reply)
}

/// Consume only this body's bytes. Existing read-ahead for a later request
/// remains in the same connection-owned, charged pending allocation.
fn video_read_exact(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    target: &mut [u8],
) -> Result<(), video_upload::Refusal> {
    let copied = target.len().min(pending.len());
    let (prefix, rest) = target.split_at_mut(copied);
    prefix.copy_from_slice(pending.get(..copied).ok_or(video_upload::INVALID)?);
    pending.drain(..copied);
    stream.read_exact(rest).map_err(|_| video_upload::INVALID)
}

fn native_video_route(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    header_end: usize,
    viewer: &Viewer,
    headers: &video_upload::Headers,
) -> Result<Reply, video_upload::Refusal> {
    use video_upload::{BUSY, INVALID, Route};
    pending.drain(..header_end);
    match headers.route {
        Route::Source | Route::Stream => {
            let file = headers.file.ok_or(INVALID)?;
            let source = viewer
                .prepare_video_source_permitted(file, headers.page, &mut || peer_open(stream))?;
            if headers.route == Route::Stream {
                // An MPEG-2 source is decoded here, so its stream stays here.
                if source.decodes_locally() {
                    return Err(crate::video_source::SourceError::NativeProducer.into());
                }
                #[cfg(test)]
                viewer.video_upload_step(crate::held::UploadStage::Stream);
                let mut reply = bare(200, "application/octet-stream", Vec::new());
                reply.owner = Some(Box::new(ReplyOwner::Stream(source)));
                Ok(reply)
            } else {
                let output = video_upload::source_json(
                    &source,
                    file,
                    headers.page,
                    viewer.inflight_counter(),
                )?;
                let mut reply = bare(200, "application/json", output.value);
                reply.owner = Some(Box::new(ReplyOwner::Body {
                    _charge: output.charge,
                }));
                Ok(reply)
            }
        }
        Route::Want => {
            let want = headers.want.ok_or(INVALID)?;
            let mut hit = viewer.want_video_frame(want)?;
            if !hit {
                // F-242: an MPEG-2 source is decoded in this process on its
                // want, under a decode permit, and the frame is held before
                // the reply, so the page draws it as any held video frame.
                let source = viewer.video_frame_source(want)?;
                if source.decodes_locally() {
                    let counter = viewer.inflight_counter();
                    let decoded = if viewer.schedules() {
                        let permit = viewer
                            .acquire_decode(None, &mut || peer_open(stream))
                            .ok_or(BUSY)?;
                        viewer.qualify_video_frame(want, &source)?;
                        permit
                            .call(move || video_upload::decode_native(source, want, counter))
                            .ok_or(BUSY)??
                    } else {
                        let _permit = viewer
                            .loan_workspace(&mut || peer_open(stream))
                            .ok_or(BUSY)?;
                        viewer.qualify_video_frame(want, &source)?;
                        video_upload::decode_native(source, want, counter)?
                    };
                    #[cfg(test)]
                    viewer.video_upload_step(crate::held::UploadStage::Converted);
                    viewer.commit_video_frame(
                        want,
                        &decoded.source,
                        decoded.charge,
                        decoded.frame,
                    )?;
                    hit = true;
                }
            }
            let mut value = video_upload::tuple(want);
            value
                .as_object_mut()
                .ok_or(INVALID)?
                .insert("hit".into(), serde_json::Value::Bool(hit));
            video_json(viewer, &value)
        }
        Route::Release => {
            viewer.release_video_slot(headers.page, headers.slot, headers.issue)?;
            video_json(
                viewer,
                &serde_json::json!({ "page": headers.page.header_value(),
                "slot": headers.slot, "issue": headers.issue }),
            )
        }
        Route::Frame => {
            let want = headers.want.ok_or(INVALID)?;
            let source = viewer.video_frame_source(want)?;
            // F-242 lead ruling S1: a source this process decodes takes no
            // planes from the page, so its frames have one producer.
            if source.decodes_locally() {
                return Err(crate::video_source::SourceError::NativeProducer.into());
            }
            let mut fixed = [0_u8; video_upload::HEADER_BYTES];
            video_read_exact(stream, pending, &mut fixed)?;
            let envelope = video_upload::envelope(&fixed, headers, &source)?;
            let mut live = || peer_open(stream);
            let body_permit = if viewer.schedules() {
                Some(viewer.acquire_body(&mut live).ok_or(BUSY)?)
            } else {
                None
            };
            let counter = viewer.inflight_counter();
            let count = envelope.payload;
            let mut payload = if let Some(permit) = &body_permit {
                permit
                    .call(move || OwnedBuffer::new(count, counter))
                    .ok_or(BUSY)??
            } else {
                OwnedBuffer::new(count, counter)?
            };
            if payload.value.capacity() > video_upload::BODY_CAP - video_upload::HEADER_BYTES {
                return Err(BUSY);
            }
            payload.value.resize(count, 0);
            #[cfg(test)]
            viewer.trace_inflight("video-payload");
            #[cfg(test)]
            viewer.video_upload_step(crate::held::UploadStage::Body);
            video_read_exact(stream, pending, &mut payload.value)?;
            let counter = viewer.inflight_counter();
            let converted = if viewer.schedules() {
                let permit = viewer
                    .acquire_decode(body_permit.as_ref().map(BodyPermit::worker), &mut || {
                        peer_open(stream)
                    })
                    .ok_or(BUSY)?;
                viewer.qualify_video_frame(want, &source)?;
                permit
                    .call(move || video_upload::convert(source, want, envelope, payload, counter))
                    .ok_or(BUSY)??
            } else {
                let _permit = viewer
                    .loan_workspace(&mut || peer_open(stream))
                    .ok_or(BUSY)?;
                viewer.qualify_video_frame(want, &source)?;
                video_upload::convert(source, want, envelope, payload, counter)?
            };
            #[cfg(test)]
            viewer.trace_inflight("video-converted");
            #[cfg(test)]
            viewer.video_upload_step(crate::held::UploadStage::Converted);
            viewer.commit_video_frame(
                want,
                &converted.source,
                converted.charge,
                converted.frame,
            )?;
            video_json(viewer, &video_upload::tuple(want))
        }
    }
}

fn read_pooled_body(
    stream: &mut TcpStream,
    pending: &mut Vec<u8>,
    header_end: usize,
    declared: usize,
    viewer: &Viewer,
) -> Result<(Vec<u8>, Option<BodyPermit>), ReadStop> {
    let mut live = || peer_open(stream);
    let Some(permit) = viewer.acquire_body(&mut live) else {
        return Err(ReadStop::Reply(busy_reply()));
    };
    let Some(mut body) = permit.call(move || exact_body(declared)) else {
        return Err(ReadStop::Reply(busy_reply()));
    };
    let capacity = body.capacity();
    viewer.enter_inflight(capacity);
    #[cfg(test)]
    viewer.trace_inflight("reading");
    if let Err(stop) = fill_prepared(stream, pending, header_end, declared, &mut body) {
        viewer.leave_inflight(capacity);
        let _ = permit.call(move || drop(body));
        return Err(stop);
    }
    Ok((body, Some(permit)))
}

fn fill_prepared<R: Read>(
    stream: &mut R,
    pending: &mut Vec<u8>,
    header_end: usize,
    declared: usize,
    body: &mut Vec<u8>,
) -> Result<(), ReadStop> {
    if body.capacity() < declared {
        return Err(ReadStop::Reply(text_reply(
            400,
            Some("body"),
            "the preview request could not be stored",
        )));
    }
    let tail = if pending.len() > header_end {
        pending.split_off(header_end)
    } else {
        Vec::new()
    };
    release_read_buffer(pending);
    if tail.len() >= declared {
        let mut incoming = tail;
        let surplus = incoming.split_off(declared);
        if !push_within(body, &incoming) {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("body"),
                "the preview request could not be stored",
            )));
        }
        if !surplus.is_empty() {
            *pending = surplus;
        }
        return Ok(());
    }
    if !push_within(body, &tail) {
        return Err(ReadStop::Reply(text_reply(
            400,
            Some("body"),
            "the preview request could not be stored",
        )));
    }
    // Larger reads reduce socket calls during folder import. Stop at the body
    // boundary so this scratch buffer cannot enlarge the pending next request.
    let mut chunk = [0_u8; 32 * 1024];
    while body.len() < declared {
        let limit = (declared - body.len()).min(chunk.len());
        let (target, _) = chunk.split_at_mut(limit);
        let n = stream.read(target).map_err(ReadStop::Io)?;
        if n == 0 {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("length"),
                "the preview request ended early",
            )));
        }
        let Some(got) = target.get(..n) else {
            return Err(ReadStop::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "read",
            )));
        };
        if !push_within(body, got) {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("body"),
                "the preview request could not be stored",
            )));
        }
    }
    Ok(())
}

fn push_within(body: &mut Vec<u8>, bytes: &[u8]) -> bool {
    let Some(new_len) = body.len().checked_add(bytes.len()) else {
        return false;
    };
    if new_len > body.capacity() {
        return false;
    }
    body.extend_from_slice(bytes);
    true
}

/// Allocate a body and count it while the following read fills it.
fn begin_body(viewer: &Viewer, declared: usize) -> Vec<u8> {
    let body = exact_body(declared);
    viewer.enter_inflight(body.capacity());
    #[cfg(test)]
    viewer.trace_inflight("reading");
    body
}

fn fill_body<R: Read>(
    stream: &mut R,
    pending: &mut Vec<u8>,
    header_end: usize,
    declared: usize,
    allocate: impl FnOnce(usize) -> Vec<u8>,
) -> Result<Vec<u8>, ReadStop> {
    let tail = if pending.len() > header_end {
        pending.split_off(header_end)
    } else {
        Vec::new()
    };
    release_read_buffer(pending);
    if tail.len() >= declared {
        let mut incoming = tail;
        let surplus = incoming.split_off(declared);
        let mut body = allocate(declared);
        body.extend_from_slice(&incoming);
        if !surplus.is_empty() {
            *pending = surplus;
        }
        return Ok(body);
    }
    let mut body = allocate(declared);
    body.extend_from_slice(&tail);
    let mut chunk = [0_u8; 8192];
    while body.len() < declared {
        let n = stream.read(&mut chunk).map_err(ReadStop::Io)?;
        if n == 0 {
            return Err(ReadStop::Reply(text_reply(
                400,
                Some("length"),
                "the preview request ended early",
            )));
        }
        let Some(got) = chunk.get(..n) else {
            return Err(ReadStop::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "read",
            )));
        };
        let need = declared - body.len();
        if got.len() <= need {
            body.extend_from_slice(got);
        } else {
            let Some(take) = got.get(..need) else {
                return Err(ReadStop::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "read",
                )));
            };
            let Some(extra) = got.get(need..) else {
                return Err(ReadStop::Io(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "read",
                )));
            };
            body.extend_from_slice(take);
            *pending = extra.to_vec();
            return Ok(body);
        }
    }
    Ok(body)
}

/// One buffer of exactly `declared` bytes.
fn exact_body(declared: usize) -> Vec<u8> {
    let mut body = Vec::new();
    body.reserve_exact(declared);
    body
}

/// Drop a connection buffer that has kept a previous body.
fn release_read_buffer(pending: &mut Vec<u8>) {
    if pending.capacity() > HEADER_CAP {
        *pending = Vec::new();
    } else {
        pending.clear();
    }
}

use crate::dicomweb::{QIDO_MAX_GENERATION, QidoScope, is_valid_uid, qido_nonce_is_valid};

/// Parsed QIDO request header metadata.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct QidoRequestHeaders {
    /// Selected QIDO scope built from validated header values.
    pub(crate) scope: QidoScope,
    /// Validated source nonce for the request.
    pub(crate) source_nonce: String,
    /// Validated generation counter.
    pub(crate) generation: u64,
}

/// Header parsing failures.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum DicwebHeaderError {
    /// Structurally invalid header block or invalid QIDO metadata.
    InvalidRequest,
    /// Missing, duplicated, or wrong Content-Type header.
    ContentType,
}

/// Tracked header names, lowercase.
const HEADER_CONTENT_TYPE: &str = "content-type";
const HEADER_X_QIDO_LEVEL: &str = "x-qido-level";
const HEADER_X_QIDO_PARENT_STUDY: &str = "x-qido-parent-study";
const HEADER_X_QIDO_PARENT_SERIES: &str = "x-qido-parent-series";
const HEADER_X_QIDO_SOURCE_NONCE: &str = "x-qido-source-nonce";
const HEADER_X_QIDO_GENERATION: &str = "x-qido-generation";

/// Valid QIDO level tokens.
const LEVEL_STUDY: &str = "study";
const LEVEL_SERIES: &str = "series";
const LEVEL_INSTANCE: &str = "instance";

/// Required media type for the request body.
const MEDIA_TYPE_DICOM_JSON: &str = "application/dicom+json";

/// Collection of tracked header occurrences.
struct TrackedFields {
    content_type: Option<String>,
    level: Option<String>,
    parent_study: Option<String>,
    parent_series: Option<String>,
    source_nonce: Option<String>,
    generation: Option<String>,
}

impl TrackedFields {
    fn new() -> Self {
        TrackedFields {
            content_type: None,
            level: None,
            parent_study: None,
            parent_series: None,
            source_nonce: None,
            generation: None,
        }
    }

    fn set_once(slot: &mut Option<String>, value: String) -> Result<(), DicwebHeaderError> {
        if slot.is_some() {
            return Err(DicwebHeaderError::InvalidRequest);
        }
        *slot = Some(value);
        Ok(())
    }

    fn record(&mut self, name: &str, value: String) -> Result<(), DicwebHeaderError> {
        if name == HEADER_CONTENT_TYPE {
            if self.content_type.is_some() {
                return Err(DicwebHeaderError::ContentType);
            }
            self.content_type = Some(value);
            return Ok(());
        }
        let slot = if name == HEADER_X_QIDO_LEVEL {
            &mut self.level
        } else if name == HEADER_X_QIDO_PARENT_STUDY {
            &mut self.parent_study
        } else if name == HEADER_X_QIDO_PARENT_SERIES {
            &mut self.parent_series
        } else if name == HEADER_X_QIDO_SOURCE_NONCE {
            &mut self.source_nonce
        } else if name == HEADER_X_QIDO_GENERATION {
            &mut self.generation
        } else {
            return Ok(());
        };
        Self::set_once(slot, value)
    }
}

/// Validate one optional parent UID header, refusing absence or bad syntax.
fn require_uid(raw: Option<&str>) -> Result<String, DicwebHeaderError> {
    let uid = match raw {
        Some(v) => v.trim().to_string(),
        None => return Err(DicwebHeaderError::InvalidRequest),
    };
    if !is_valid_uid(&uid) {
        return Err(DicwebHeaderError::InvalidRequest);
    }
    Ok(uid)
}

/// Parse the bounded raw header block for the POST /dicweb/qido route.
///
/// The first line (request line) is skipped and final empty lines are
/// ignored. Only the six tracked header names are interpreted; every other
/// header is discarded without retention. No input value is returned in any
/// error variant.
pub(crate) fn parse_qido_request_headers(
    header: &str,
) -> Result<QidoRequestHeaders, DicwebHeaderError> {
    let mut fields = TrackedFields::new();

    for line in header.split("\r\n").skip(1) {
        if line.is_empty() {
            continue;
        }
        let (name_raw, value_raw) = match line.split_once(':') {
            Some(pair) => pair,
            None => return Err(DicwebHeaderError::InvalidRequest),
        };
        let name = name_raw.to_ascii_lowercase();
        let value = value_raw.trim().to_string();
        fields.record(&name, value)?;
    }

    let content_type_raw = match fields.content_type {
        Some(v) => v,
        None => return Err(DicwebHeaderError::ContentType),
    };
    let media_ok = match content_type_raw.split(';').next() {
        Some(m) => m.trim().eq_ignore_ascii_case(MEDIA_TYPE_DICOM_JSON),
        None => false,
    };
    if !media_ok {
        return Err(DicwebHeaderError::ContentType);
    }

    let level = match fields.level {
        Some(v) => v,
        None => return Err(DicwebHeaderError::InvalidRequest),
    };

    let scope = match level.as_str() {
        LEVEL_STUDY => {
            if fields.parent_study.is_some() || fields.parent_series.is_some() {
                return Err(DicwebHeaderError::InvalidRequest);
            }
            QidoScope::Study
        }
        LEVEL_SERIES => {
            if fields.parent_series.is_some() {
                return Err(DicwebHeaderError::InvalidRequest);
            }
            let study_uid = require_uid(fields.parent_study.as_deref())?;
            QidoScope::Series { study_uid }
        }
        LEVEL_INSTANCE => {
            let study_uid = require_uid(fields.parent_study.as_deref())?;
            let series_uid = require_uid(fields.parent_series.as_deref())?;
            QidoScope::Instance {
                study_uid,
                series_uid,
            }
        }
        _ => return Err(DicwebHeaderError::InvalidRequest),
    };

    let source_nonce = match fields.source_nonce {
        Some(ref n) => n.trim().to_string(),
        None => return Err(DicwebHeaderError::InvalidRequest),
    };
    if !qido_nonce_is_valid(&source_nonce) {
        return Err(DicwebHeaderError::InvalidRequest);
    }

    let generation_raw = match fields.generation {
        Some(ref g) => g.trim().to_string(),
        None => return Err(DicwebHeaderError::InvalidRequest),
    };
    let generation: u64 = match generation_raw.parse() {
        Ok(g) => g,
        Err(_) => return Err(DicwebHeaderError::InvalidRequest),
    };
    if generation > QIDO_MAX_GENERATION {
        return Err(DicwebHeaderError::InvalidRequest);
    }
    if generation.to_string() != generation_raw {
        return Err(DicwebHeaderError::InvalidRequest);
    }

    Ok(QidoRequestHeaders {
        scope,
        source_nonce,
        generation,
    })
}

fn split_header_parts(value: &str) -> Result<Vec<&str>, DicwebHeaderError> {
    let mut parts: Vec<&str> = Vec::new();
    let mut start = 0usize;
    let mut in_quotes = false;
    let mut escaped = false;
    for (index, ch) in value.char_indices() {
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quotes = false;
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ';' {
            parts.push(
                value
                    .get(start..index)
                    .ok_or(DicwebHeaderError::ContentType)?,
            );
            start = index + 1;
        }
    }
    if in_quotes || escaped {
        return Err(DicwebHeaderError::ContentType);
    }
    parts.push(value.get(start..).ok_or(DicwebHeaderError::ContentType)?);
    Ok(parts)
}

fn unquote_value(raw: &str) -> Result<String, DicwebHeaderError> {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let inner = rest
            .strip_suffix('"')
            .ok_or(DicwebHeaderError::ContentType)?;
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some(next) => out.push(next),
                    None => return Err(DicwebHeaderError::ContentType),
                }
            } else {
                out.push(ch);
            }
        }
        Ok(out)
    } else if trimmed.contains('"') {
        Err(DicwebHeaderError::ContentType)
    } else {
        Ok(trimmed.to_string())
    }
}

fn is_boundary_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(
            ch,
            '\'' | '(' | ')' | '+' | '_' | ',' | '-' | '.' | '/' | ':' | '=' | '?' | ' '
        )
}

fn valid_boundary(value: &str) -> bool {
    if value.ends_with(' ') {
        return false;
    }
    let mut count = 0usize;
    for ch in value.chars() {
        if !is_boundary_char(ch) {
            return false;
        }
        count += 1;
        if count > 70 {
            return false;
        }
    }
    count >= 1
}

fn dicweb_instance_boundary(value: &str) -> Result<String, DicwebHeaderError> {
    let parts = split_header_parts(value)?;
    let mut iter = parts.iter();
    let base = iter
        .next()
        .ok_or(DicwebHeaderError::ContentType)?
        .trim()
        .to_ascii_lowercase();
    if base != "multipart/related" {
        return Err(DicwebHeaderError::ContentType);
    }
    let mut params: Vec<(String, String)> = Vec::new();
    for part in iter {
        let part = part.trim();
        let (raw_name, raw_value) = part.split_once('=').ok_or(DicwebHeaderError::ContentType)?;
        let name = raw_name.trim().to_ascii_lowercase();
        if name.is_empty() {
            return Err(DicwebHeaderError::ContentType);
        }
        let parsed = unquote_value(raw_value)?;
        if parsed.is_empty() {
            return Err(DicwebHeaderError::ContentType);
        }
        if params.iter().any(|(existing, _)| *existing == name) {
            return Err(DicwebHeaderError::ContentType);
        }
        params.push((name, parsed));
    }
    let mut seen_type = false;
    let mut boundary: Option<String> = None;
    for (name, val) in &params {
        if name == "type" {
            seen_type = true;
            if !val.trim().eq_ignore_ascii_case("application/dicom") {
                return Err(DicwebHeaderError::ContentType);
            }
        } else if name == "boundary" {
            if !valid_boundary(val) {
                return Err(DicwebHeaderError::ContentType);
            }
            boundary = Some(val.clone());
        }
    }
    if !seen_type {
        return Err(DicwebHeaderError::ContentType);
    }
    boundary.ok_or(DicwebHeaderError::ContentType)
}

struct HeaderParts {
    method: String,
    path: String,
    length: Option<usize>,
    frame: FrameRequest,
    file_id: Option<FileId>,
    page: Option<PageToken>,
    compare_hold: Option<u32>,
    points: PointsHeader,
    shape: Option<String>,
    region: Option<String>,
    /// The F-246 display headers as they arrived, resolved on `/preview`
    /// only, after that route's own held-file, frame and window checks. The
    /// way `PointsHeader` is `/value`'s alone, a malformed display set never
    /// refuses another route.
    display: DisplayHeaders,
    close: bool,
}

/// `X-Ocelli-Points` as it arrived. It is parsed by `/value` only, so a
/// malformed list never refuses another route.
#[derive(Debug, Default)]
enum PointsHeader {
    #[default]
    Absent,
    One(String),
    Repeated,
}

/// Most points one `/value` request may name.
const MAX_POINTS: usize = 64;

/// Longest `/measure` body, 256 KiB. A longer one is refused from its
/// declared length, before any of it is read.
const MEASURE_BODY_CAP: usize = 256 * 1024;

/// The `/forget` body that names a page token: these five bytes, then the
/// token. No id starts with it, because `p` and `g` are not hex digits.
const PAGE_WORD: &[u8] = b"page ";

/// Most ids one `/forget` body may name.
const FORGET_LINES: usize = 65_536;

/// Longest id line: two `u64` in at most sixteen hex digits, the dot and the LF.
const FORGET_LINE_MAX: usize = 16 + 1 + 16 + 1;

/// Longest `/forget` body, 4 MiB. A longer one is refused from its declared
/// length, before any of it is read. [`FORGET_LINES`] ids of the longest
/// form fit inside it, so the line count is the cap a valid body meets.
const FORGET_BODY_CAP: usize = 4 * 1024 * 1024;
const _: () = assert!(FORGET_LINES * FORGET_LINE_MAX <= FORGET_BODY_CAP);
const _: () = assert!(FORGET_BODY_CAP < BODY_CAP);

/// Most images one `/series-window` list may name, F-227.
const SERIES_LINES: usize = 65_536;

/// Longest series line: an id, a space, a `u32` frame in ten digits and the LF.
const SERIES_LINE_MAX: usize = 16 + 1 + 16 + 1 + 10 + 1;

/// Longest `/series-window` body. [`SERIES_LINES`] lines of the longest form
/// fit inside it, so the line count is the cap a valid body meets.
const SERIES_BODY_CAP: usize = 4 * 1024 * 1024;
const _: () = assert!(SERIES_LINES * SERIES_LINE_MAX <= SERIES_BODY_CAP);
const _: () = assert!(SERIES_BODY_CAP < BODY_CAP);

/// Decimal digits of `value`.
const fn digits(value: usize) -> usize {
    let mut count = 1;
    let mut rest = value / 10;
    while rest > 0 {
        count += 1;
        rest /= 10;
    }
    count
}

/// One listed image at its longest: a space, a UID, a space and a token.
const LINK_IMAGE_MAX: usize = 1 + UID_MAX_CHARS + 1 + TOKEN_MAX_CHARS;
/// The longest purpose word, `grid`.
const LINK_PURPOSE_MAX_CHARS: usize = 4;
/// `source <cell> <purpose> <uid> <token>` and its newline. The cell field
/// is a count of at most `COUNT_FIELD_CHARS` digits, so the bound holds
/// whatever value the grammar admits, including a leading-zero cell.
const LINK_SOURCE_LINE_MAX: usize = SOURCE_WORD.len()
    + 1
    + LINK_PURPOSE_MAX_CHARS
    + 1
    + COUNT_FIELD_CHARS
    + 1
    + UID_MAX_CHARS
    + 1
    + TOKEN_MAX_CHARS
    + 1;
/// `target <cell> <shown> <scroll>`, `FRAME_LIST_CAP` images and a newline.
const LINK_TARGET_LINE_MAX: usize = TARGET_WORD.len()
    + 1
    + digits(CELLS - 1)
    + 1
    + digits(FRAME_LIST_CAP - 1)
    + 1
    + 1
    + FRAME_LIST_CAP * LINK_IMAGE_MAX
    + 1;
/// Every shown cell may be a target: a target line's cell may equal a
/// source cell when the target holds a toggle, and the self pair is skipped
/// rather than refusing the body.
const LINK_TARGETS: usize = CELLS;
/// Longest `/link` body. A longer one is refused from its declared length,
/// before any of it is read. Its terms are the grammar in `link.rs`:
/// `LINK_SOURCES` source lines and `LINK_TARGETS` target lines.
const LINK_BODY_CAP: usize =
    LINK_SOURCES * LINK_SOURCE_LINE_MAX + LINK_TARGETS * LINK_TARGET_LINE_MAX;
const _: () = assert!(LINK_BODY_CAP < BODY_CAP);
const _: () = assert!(COUNT_FIELD_CHARS >= digits(FRAME_LIST_CAP - 1));

/// `source <cell> <uid> <plane> <x> <y>` and its newline, each field at its
/// longest. The cell field is a count of at most `COUNT_FIELD_CHARS`
/// digits, so the bound holds whatever value the grammar admits, including
/// a leading-zero cell, and the two number fields are the measured
/// [`CURSOR_NUMBER_CHARS`] each.
const CURSOR_SOURCE_LINE_MAX: usize = SOURCE_WORD.len()
    + 1
    + COUNT_FIELD_CHARS
    + 1
    + UID_MAX_CHARS
    + 1
    + TOKEN_MAX_CHARS
    + 1
    + CURSOR_NUMBER_CHARS
    + 1
    + CURSOR_NUMBER_CHARS
    + 1;
/// `point <uid> <x> <y> <z>` and its newline.
const CURSOR_POINT_LINE_MAX: usize =
    POINT_WORD.len() + 1 + UID_MAX_CHARS + 3 * (CURSOR_NUMBER_CHARS + 1) + 1;
/// `target <cell> <shown>`, `FRAME_LIST_CAP` images and a newline. A
/// cursor target line has no scroll field: a cursor target always follows
/// the nearest slice.
const CURSOR_TARGET_LINE_MAX: usize = TARGET_WORD.len()
    + 1
    + digits(CELLS - 1)
    + 1
    + digits(FRAME_LIST_CAP - 1)
    + FRAME_LIST_CAP * LINK_IMAGE_MAX
    + 1;
/// Longest `/cursor` body. A longer one is refused from its declared
/// length, before any of it is read. The grammar admits one head line and
/// targets on every cell but the source's, so a stack-source body's
/// longest form is a source line and `CELLS - 1` target lines, and an MPR
/// body's is a point line and `CELLS` of them. The cap is the larger,
/// which the point form is, so a body of exactly [`CURSOR_BODY_CAP`] bytes
/// is a body the grammar admits.
pub const CURSOR_BODY_CAP: usize = CURSOR_POINT_LINE_MAX + CELLS * CURSOR_TARGET_LINE_MAX;
const _: () = assert!(
    CURSOR_POINT_LINE_MAX + CELLS * CURSOR_TARGET_LINE_MAX
        >= CURSOR_SOURCE_LINE_MAX + (CELLS - 1) * CURSOR_TARGET_LINE_MAX
);
const _: () = assert!(CURSOR_BODY_CAP < BODY_CAP);

fn parse_header(header: &str) -> Result<HeaderParts, Reply> {
    let mut lines = header.split("\r\n");
    let Some(request) = lines.next() else {
        return Err(text_reply(
            400,
            Some("header"),
            "the preview request is empty",
        ));
    };
    let mut parts = request.split(' ');
    let Some(method) = parts.next() else {
        return Err(text_reply(
            400,
            Some("header"),
            "the preview request is empty",
        ));
    };
    let Some(raw_path) = parts.next() else {
        return Err(text_reply(
            400,
            Some("header"),
            "the preview request has no path",
        ));
    };
    if method != "GET" && method != "POST" {
        return Err(text_reply(
            400,
            Some("method"),
            "the preview request method is not supported",
        ));
    }
    let path = match raw_path.split('?').next() {
        Some(bare) => bare,
        None => raw_path,
    };
    let version = parts.next().unwrap_or("");
    let mut close = version != "HTTP/1.1";
    let mut length = None;
    let mut seen_length = false;
    let mut seen_frame = false;
    let mut seen_invert = false;
    let mut seen_center = false;
    let mut seen_width = false;
    let mut seen_function = false;
    let mut seen_preset = false;
    let mut seen_file = false;
    let mut seen_shape = false;
    let mut seen_region = false;
    let mut seen_index = false;
    let mut seen_series = false;
    let mut seen_page = false;
    let mut seen_hold = false;
    let mut compare_hold = None;
    let mut seen_overlays = false;
    let mut display = DisplayHeaders::default();
    let mut page = None;
    let mut shape = None;
    let mut region = None;
    let mut frame = FrameRequest::default();
    let mut file_id = None;
    let mut points = PointsHeader::Absent;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            return Err(text_reply(
                400,
                Some("header"),
                "the preview request header is not usable",
            ));
        };
        let text = value.trim_matches(' ');
        if name.eq_ignore_ascii_case("content-length") {
            if seen_length {
                return Err(text_reply(
                    400,
                    Some("length"),
                    "the preview request has two lengths",
                ));
            }
            seen_length = true;
            let parsed = text.parse::<usize>().map_err(|_| {
                text_reply(
                    400,
                    Some("length"),
                    "the preview request length is not a number",
                )
            })?;
            length = Some(parsed);
        } else if name.eq_ignore_ascii_case("connection") {
            if connection_closes(text) {
                close = true;
            }
        } else if name.eq_ignore_ascii_case("x-ocelli-file") {
            once(&mut seen_file)?;
            file_id = Some(FileId::parse(text).ok_or_else(header_unusable)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-page") {
            once(&mut seen_page)?;
            page = Some(PageToken::parse(text).ok_or_else(header_unusable)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-hold") {
            once(&mut seen_hold)?;
            compare_hold = Some(parse_compare_hold(text).ok_or_else(header_unusable)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-frame") {
            once(&mut seen_frame)?;
            frame.frame = text.parse::<u32>().map_err(|_| header_unusable())?;
        } else if name.eq_ignore_ascii_case("x-ocelli-invert") {
            once(&mut seen_invert)?;
            frame.invert = match text {
                "0" => false,
                "1" => true,
                _ => return Err(header_unusable()),
            };
        } else if name.eq_ignore_ascii_case("x-ocelli-window-center") {
            once(&mut seen_center)?;
            frame.window_center = Some(parse_finite(text)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-window-width") {
            once(&mut seen_width)?;
            frame.window_width = Some(parse_finite(text)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-window-function") {
            once(&mut seen_function)?;
            frame.window_function = Some(parse_function(text)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-points") {
            points = match points {
                PointsHeader::Absent => PointsHeader::One(text.to_owned()),
                PointsHeader::One(_) | PointsHeader::Repeated => PointsHeader::Repeated,
            };
        } else if name.eq_ignore_ascii_case("x-ocelli-shape") {
            once(&mut seen_shape)?;
            shape = Some(text.to_owned());
        } else if name.eq_ignore_ascii_case("x-ocelli-region") {
            once(&mut seen_region)?;
            region = Some(text.to_owned());
        } else if name.eq_ignore_ascii_case("x-ocelli-window-index") {
            once(&mut seen_index)?;
            frame.window_index = Some(text.parse::<u32>().map_err(|_| window_unusable())?);
        } else if name.eq_ignore_ascii_case("x-ocelli-series-window") {
            once(&mut seen_series)?;
            frame.series_window = Some(parse_series_window(text)?);
        } else if name.eq_ignore_ascii_case("x-ocelli-window-preset") {
            once(&mut seen_preset)?;
            frame.window_preset =
                Some(window_preset_from_token(text).map_err(|_| window_unusable())?);
        } else if path == "/preview" && name.eq_ignore_ascii_case("x-ocelli-filter") {
            use ocelli_compute::{Filter, FilterKind};
            if frame.filter.is_some() {
                return Err(header_unusable());
            }
            let (name, amount) = text.split_once(':').ok_or_else(header_unusable)?;
            let kind = match name {
                "denoise" => FilterKind::Denoise,
                "smooth" => FilterKind::Smooth,
                "sharpen" => FilterKind::Sharpen,
                "gradient" => FilterKind::Gradient,
                _ => return Err(header_unusable()),
            };
            let strength = amount.parse::<u8>().map_err(|_| header_unusable())?;
            if strength.to_string() != amount {
                return Err(header_unusable());
            }
            frame.filter = Some(Filter::new(kind, strength).map_err(|_| header_unusable())?);
        } else if name.eq_ignore_ascii_case("x-ocelli-overlays") {
            // F-247. `0` hides the mask, absence or `1` draws it.
            once(&mut seen_overlays)?;
            frame.hide_presentation_mask = match text {
                "0" => true,
                "1" => false,
                _ => return Err(header_unusable()),
            };
        } else if path == "/preview" && name.eq_ignore_ascii_case("x-ocelli-seg-edit") {
            display.seg_edit = Some(if display.seg_edit.is_none() {
                segmentation::revision(text)
                    .filter(|&value| value > 0)
                    .ok_or(())
            } else {
                Err(())
            });
        } else if path == "/preview" && name.eq_ignore_ascii_case("x-ocelli-acquired-seg") {
            display.acquired_seg = Some(if display.acquired_seg.is_none() {
                segmentation::revision(text)
                    .filter(|&value| value > 0)
                    .ok_or(())
            } else {
                Err(())
            });
        } else if name.eq_ignore_ascii_case("x-ocelli-interpolation") {
            if display.mode.is_some() {
                display.unusable = true;
            }
            display.mode = parse_display_number(text);
        } else if name.eq_ignore_ascii_case("x-ocelli-display-width") {
            if display.width.is_some() {
                display.unusable = true;
            }
            display.width = parse_display_number(text);
        } else if name.eq_ignore_ascii_case("x-ocelli-display-height") {
            if display.height.is_some() {
                display.unusable = true;
            }
            display.height = parse_display_number(text);
        }
    }
    if frame.filter.is_some()
        && (display.seg_edit.is_some() || display.acquired_seg.is_some() || display.mode.is_some())
    {
        return Err(error_reply(PreviewError::FilterUnavailable));
    }
    Ok(HeaderParts {
        method: method.to_owned(),
        path: path.to_owned(),
        length,
        frame,
        file_id,
        page,
        compare_hold,
        points,
        shape,
        region,
        display,
        close,
    })
}

/// The F-246 display headers as they arrived. They are resolved by
/// `/preview` only, so a malformed or overlarge set never refuses another
/// route, the way `PointsHeader` is `/value`'s alone.
#[derive(Debug, Default)]
struct DisplayHeaders {
    seg_edit: Option<Result<u64, ()>>,
    acquired_seg: Option<Result<u64, ()>>,
    mode: Option<u32>,
    width: Option<u32>,
    height: Option<u32>,
    /// A display header arrived twice or was not a plain count.
    unusable: bool,
}

/// Resolve the display headers on `/preview`, F-246. The three headers must
/// occur together, once each, digits only. Unknown modes, partial sets,
/// non-integers and a product that no u32 reply can carry refuse 400
/// `interpolation`. A target above MAX_PIXELS refuses `too-large`, also
/// before any allocation.
///
/// # Errors
///
/// [`display_request_unusable`] for an unusable or partial set, and the
/// `too-large` reply for a target above the preview's pixel cap.
fn display_request_from(headers: &DisplayHeaders) -> Result<Option<DisplayRequest>, Reply> {
    if headers.unusable {
        return Err(display_request_unusable());
    }
    let (Some(mode), Some(width), Some(height)) = (headers.mode, headers.width, headers.height)
    else {
        if headers.mode.is_none() && headers.width.is_none() && headers.height.is_none() {
            return Ok(None);
        }
        return Err(display_request_unusable());
    };
    match DisplayRequest::new(mode, width, height) {
        Ok(display) => Ok(Some(display)),
        Err(DisplayRequestError::Mode | DisplayRequestError::Extent) => {
            Err(display_request_unusable())
        }
        Err(DisplayRequestError::TooLarge) => Err(text_reply(
            400,
            Some("too-large"),
            "the display target is larger than this preview will draw",
        )),
    }
}

/// One display header's unsigned integer, F-246. `None` for anything a u32
/// does not read, including a leading `+` and a non-integer text: the plan's
/// display request is a positive u32, and the refusal belongs to the route
/// that resolves the headers.
fn parse_display_number(text: &str) -> Option<u32> {
    // Digits only. `parse` alone would also take a leading `+`.
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok()
}

fn display_request_unusable() -> Reply {
    text_reply(
        400,
        Some("interpolation"),
        "the display request could not be applied",
    )
}

fn connection_closes(value: &str) -> bool {
    value
        .split(',')
        .any(|part| part.trim().eq_ignore_ascii_case("close"))
}

fn once(seen: &mut bool) -> Result<(), Reply> {
    if *seen {
        return Err(header_unusable());
    }
    *seen = true;
    Ok(())
}

fn header_unusable() -> Reply {
    text_reply(
        400,
        Some("header"),
        "the preview request header is not usable",
    )
}

fn parse_finite(text: &str) -> Result<f32, Reply> {
    let value = text.parse::<f32>().map_err(|_| window_unusable())?;
    if !value.is_finite() {
        return Err(window_unusable());
    }
    Ok(value)
}

/// `X-Ocelli-Series-Window: <center> <width>`, F-227. Two finite numbers as
/// `/series-window` wrote them. A width that is not positive is refused in
/// `validate_frame_request`, with every other window conflict.
fn parse_series_window(text: &str) -> Result<(f32, f32), Reply> {
    let (center, width) = text.split_once(' ').ok_or_else(window_unusable)?;
    Ok((parse_finite(center)?, parse_finite(width)?))
}

fn parse_function(text: &str) -> Result<VoiFunction, Reply> {
    window_function_from_token(text).map_err(|_| window_unusable())
}

fn window_unusable() -> Reply {
    text_reply(
        400,
        Some("window"),
        "the window or presentation could not be applied",
    )
}

fn header_end_at(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|start| start + 4)
}

use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InstanceRequestHeaders {
    pub(crate) identity: crate::dicomweb::InstanceIdentity,
    pub(crate) source_nonce: String,
    pub(crate) generation: u64,
    pub(crate) boundary: String,
}

/// Parse the bounded raw header block for the POST /dicweb/instance route.
///
/// The first line (request line) is skipped and final empty lines are
/// ignored. Only the six tracked header names are interpreted; every other
/// header is discarded without retention. Duplicate tracked names are
/// refused. No input value is returned in any error variant.
pub(crate) fn parse_instance_request_headers(
    header: &str,
) -> Result<InstanceRequestHeaders, DicwebHeaderError> {
    let mut fields: BTreeMap<String, String> = BTreeMap::new();

    for line in header.split("\r\n").skip(1) {
        if line.is_empty() {
            continue;
        }
        let (name_raw, value_raw) = match line.split_once(':') {
            Some(pair) => pair,
            None => return Err(DicwebHeaderError::InvalidRequest),
        };
        let name = name_raw.to_ascii_lowercase();
        if name != HEADER_CONTENT_TYPE
            && name != HEADER_X_INSTANCE_STUDY_UID
            && name != HEADER_X_INSTANCE_SERIES_UID
            && name != HEADER_X_INSTANCE_SOP_UID
            && name != HEADER_X_WADO_SOURCE_NONCE
            && name != HEADER_X_WADO_GENERATION
        {
            continue;
        }
        let value = value_raw.trim().to_string();
        let is_content_type = name == HEADER_CONTENT_TYPE;
        let replaced = fields.insert(name, value);
        if replaced.is_some() {
            if is_content_type {
                return Err(DicwebHeaderError::ContentType);
            }
            return Err(DicwebHeaderError::InvalidRequest);
        }
    }

    let content_type_raw = match fields.get(HEADER_CONTENT_TYPE) {
        Some(v) => v.clone(),
        None => return Err(DicwebHeaderError::ContentType),
    };
    let boundary = dicweb_instance_boundary(&content_type_raw)?;

    let study_uid = require_uid(fields.get(HEADER_X_INSTANCE_STUDY_UID).map(|v| v.as_str()))?;
    let series_uid = require_uid(fields.get(HEADER_X_INSTANCE_SERIES_UID).map(|v| v.as_str()))?;
    let instance_uid = require_uid(fields.get(HEADER_X_INSTANCE_SOP_UID).map(|v| v.as_str()))?;

    let source_nonce = match fields.get(HEADER_X_WADO_SOURCE_NONCE) {
        Some(n) => n.trim().to_string(),
        None => return Err(DicwebHeaderError::InvalidRequest),
    };
    if !qido_nonce_is_valid(&source_nonce) {
        return Err(DicwebHeaderError::InvalidRequest);
    }

    let generation_raw = match fields.get(HEADER_X_WADO_GENERATION) {
        Some(g) => g.trim().to_string(),
        None => return Err(DicwebHeaderError::InvalidRequest),
    };
    let generation: u64 = match generation_raw.parse() {
        Ok(g) => g,
        Err(_) => return Err(DicwebHeaderError::InvalidRequest),
    };
    if generation > QIDO_MAX_GENERATION {
        return Err(DicwebHeaderError::InvalidRequest);
    }
    if generation.to_string() != generation_raw {
        return Err(DicwebHeaderError::InvalidRequest);
    }

    Ok(InstanceRequestHeaders {
        identity: crate::dicomweb::InstanceIdentity {
            study_uid,
            series_uid,
            instance_uid,
        },
        source_nonce,
        generation,
        boundary,
    })
}

/// Tracked instance route header names, lowercase.
const HEADER_X_INSTANCE_STUDY_UID: &str = "x-wado-study-instance-uid";
const HEADER_X_INSTANCE_SERIES_UID: &str = "x-wado-series-instance-uid";
const HEADER_X_INSTANCE_SOP_UID: &str = "x-wado-sop-instance-uid";
const HEADER_X_WADO_SOURCE_NONCE: &str = "x-wado-source-nonce";
const HEADER_X_WADO_GENERATION: &str = "x-wado-generation";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DicwebRefusal {
    InvalidRequest,
    AllocationRefused,
    ContentType,
    InvalidValue,
    HttpStatus,
}

fn fixed_json_bytes(variant_name: &'static str) -> Vec<u8> {
    let mut body = Vec::with_capacity(variant_name.len() + 12);
    body.extend_from_slice(b"{\"code\":\"");
    body.extend_from_slice(variant_name.as_bytes());
    body.extend_from_slice(b"\"}");
    body
}

fn dicweb_refusal_reply(error: DicwebRefusal) -> Reply {
    match error {
        DicwebRefusal::InvalidRequest => {
            bare(400, "application/json", fixed_json_bytes("InvalidRequest"))
        }
        DicwebRefusal::AllocationRefused => bare(
            413,
            "application/json",
            fixed_json_bytes("AllocationRefused"),
        ),
        DicwebRefusal::ContentType => {
            bare(415, "application/json", fixed_json_bytes("ContentType"))
        }
        DicwebRefusal::InvalidValue => {
            bare(422, "application/json", fixed_json_bytes("InvalidValue"))
        }
        DicwebRefusal::HttpStatus => bare(503, "application/json", fixed_json_bytes("HttpStatus")),
    }
}

impl From<crate::dicomweb::QidoError> for DicwebRefusal {
    fn from(value: crate::dicomweb::QidoError) -> Self {
        match value {
            crate::dicomweb::QidoError::InvalidRequest => DicwebRefusal::InvalidRequest,
            crate::dicomweb::QidoError::InvalidValue => DicwebRefusal::InvalidValue,
            crate::dicomweb::QidoError::AllocationRefused => DicwebRefusal::AllocationRefused,
        }
    }
}

impl From<crate::dicomweb::InstanceError> for DicwebRefusal {
    fn from(value: crate::dicomweb::InstanceError) -> Self {
        match value {
            crate::dicomweb::InstanceError::InvalidRequest => DicwebRefusal::InvalidRequest,
            crate::dicomweb::InstanceError::InvalidValue => DicwebRefusal::InvalidValue,
            crate::dicomweb::InstanceError::AllocationRefused => DicwebRefusal::AllocationRefused,
            crate::dicomweb::InstanceError::ContentType => DicwebRefusal::ContentType,
        }
    }
}

impl From<DicwebHeaderError> for DicwebRefusal {
    fn from(value: DicwebHeaderError) -> Self {
        match value {
            DicwebHeaderError::InvalidRequest => DicwebRefusal::InvalidRequest,
            DicwebHeaderError::ContentType => DicwebRefusal::ContentType,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview_frame;

    #[test]
    fn f245_dicweb_route_native_header_cap() -> Result<(), String> {
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });

        let build_header = |total: usize, target: &str| -> Result<String, String> {
            let head = format!(
                "POST {target} HTTP/1.1\r\n\
                 Host: 127.0.0.1\r\n\
                 Content-Type: application/dicom+json\r\n\
                 X-Qido-Level: study\r\n\
                 X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n\
                 X-Qido-Generation: 1\r\n\
                 Content-Length: 2\r\n\
                 Connection: close\r\n"
            );
            let overhead = head.len() + "X-Pad: ".len() + "\r\n".len() + "\r\n".len();
            if total < overhead {
                return Err("target below minimum header size".to_string());
            }
            let pad = total - overhead;
            let mut header = head;
            header.push_str("X-Pad: ");
            for _ in 0..pad {
                header.push('0');
            }
            header.push_str("\r\n\r\n");
            Ok(header)
        };

        for (target, total, fragmented) in [
            ("/dicweb/qido", HEADER_CAP, false),
            ("/dicweb/qido", HEADER_CAP, true),
            ("/dicweb/qido", HEADER_CAP + 1, false),
            ("/dicweb/qido", HEADER_CAP + 1, true),
            ("/dicweb/qido?x", HEADER_CAP, false),
            ("/dicweb/qido?x", HEADER_CAP, true),
            ("/dicweb/qido?x", HEADER_CAP + 1, false),
            ("/dicweb/qido?x", HEADER_CAP + 1, true),
        ] {
            let header = build_header(total, target)?;
            if header.len() != total {
                return Err(format!(
                    "header length {} != target {}",
                    header.len(),
                    total
                ));
            }

            let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let addr = listener.local_addr().map_err(|e| e.to_string())?;

            let mut client = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
            let mut server = listener.accept().map_err(|e| e.to_string())?.0;
            server
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .map_err(|e| e.to_string())?;

            client
                .write_all(header.as_bytes())
                .map_err(|e| e.to_string())?;
            client.write_all(b"[]").map_err(|e| e.to_string())?;
            client
                .shutdown(std::net::Shutdown::Write)
                .map_err(|e| e.to_string())?;

            let mut pending: Vec<u8> = Vec::new();
            if fragmented {
                let mut seven = [0_u8; 7];
                server.read_exact(&mut seven).map_err(|e| e.to_string())?;
                pending.extend_from_slice(&seven);
            }

            match read_request(&mut server, &mut pending, 0, &viewer) {
                Ok(mut request) => {
                    if total != HEADER_CAP {
                        return Err("expected header refusal but request was accepted".to_string());
                    }
                    if request.body != b"[]" {
                        return Err("request body mismatch".to_string());
                    }
                    let mut charge = BodyCharge {
                        viewer: &viewer,
                        bytes: request.body_charge,
                        counted: request.body_counted,
                        slot: request.body_slot.take(),
                    };
                    let (reply, _home) = route(&viewer, request, None, &mut charge);
                    drop(charge);
                    if viewer.memory_census().inflight != 0 {
                        return Err("inflight not zero after charge drop".to_string());
                    }
                    if reply.status != 200 {
                        return Err(format!("expected 200 for exact cap, got {}", reply.status));
                    }
                    if reply.content_type != "application/json" {
                        return Err(format!("content_type mismatch: {}", reply.content_type));
                    }
                    if reply.error.is_some() {
                        return Err("unexpected error field".to_string());
                    }
                }
                Err(ReadStop::Reply(reply)) => {
                    if total != HEADER_CAP + 1 {
                        return Err(format!(
                            "unexpected refusal at exact cap: status {}",
                            reply.status
                        ));
                    }
                    if reply.status != 400 {
                        return Err(format!("expected 400 for over-cap, got {}", reply.status));
                    }
                    if reply.content_type != "application/json" {
                        return Err(format!("content_type mismatch: {}", reply.content_type));
                    }
                    if reply.error.is_some() {
                        return Err("unexpected error field".to_string());
                    }
                    let parsed: serde_json::Value =
                        serde_json::from_slice(&reply.body).map_err(|e| e.to_string())?;
                    if parsed != serde_json::json!({"code": "InvalidRequest"}) {
                        return Err(format!("body mismatch: {}", parsed));
                    }
                    if viewer.memory_census().inflight != 0 {
                        return Err("inflight not zero after refusal".to_string());
                    }
                }
                Err(ReadStop::Io(e)) => return Err(e.to_string()),
                Err(ReadStop::CleanClose) => return Err("unexpected clean close".to_string()),
            }
        }
        Ok(())
    }

    #[test]
    fn f245_dicweb_route_wado_tuple_refusal_retry() -> Result<(), String> {
        const F245_A_MULTIPART_HEX: &str = "2D2D663234352D7761646F2D626F756E646172790D0A436F6E74656E742D547970653A206170706C69636174696F6E2F6469636F6D0D0A436F6E74656E742D4C6F636174696F6E3A202F73796E7468657469632F696E7374616E63650D0A436F6E74656E742D4C656E6774683A203435380D0A0D0A00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000004449434D02000000554C04007C000000020001004F4200000200000000010200020055491A00312E322E3834302E31303030382E352E312E342E312E312E32000200030055490600322E32352E330200100055491400312E322E3834302E31303030382E312E322E31000200120055490800322E32352E3939000200130053480A004632343553594E5448200800160055491A00312E322E3834302E31303030382E352E312E342E312E312E32000800180055490600322E32352E330800600043530200435420000D0055490600322E32352E3120000E0055490600322E32352E32280002005553020001002800040043530C004D4F4E4F4348524F4D4532202800100055530200010028001100555302000100280000015553020010002800010155530200100028000201555302000F0028000301555302000000E07F10004F5700000200000000000D0A2D2D663234352D7761646F2D626F756E646172792D2D0D0A";
        const F245_A_MULTIPART_SHA256: &str =
            "06364c3195af83700d11dd3f3c6768d5aa5827b9cbc4d4cd466752ce0f77c04b";
        const F245_A_MULTIPART_LEN: usize = 601;

        let mut fixture = Vec::with_capacity(F245_A_MULTIPART_LEN);
        let mut chars = F245_A_MULTIPART_HEX.as_bytes();
        if !chars.len().is_multiple_of(2) {
            return Err("fixture hex had odd length".to_string());
        }
        while let Some(pair) = chars.get(..2) {
            let pair = std::str::from_utf8(pair).map_err(|e| e.to_string())?;
            fixture.push(u8::from_str_radix(pair, 16).map_err(|e| e.to_string())?);
            chars = chars.get(2..).unwrap_or(&[]);
        }
        if fixture.len() != F245_A_MULTIPART_LEN {
            return Err(format!("fixture length {}", fixture.len()));
        }

        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });

        let cases: Vec<(&str, bool)> =
            vec![("2.25.3", true), ("2.25.999", false), ("2.25.3", true)];

        let success = serde_json::json!({
            "identity": {
                "studyUid": "2.25.1",
                "seriesUid": "2.25.2",
                "instanceUid": "2.25.3",
            },
            "rawBodySha256": F245_A_MULTIPART_SHA256,
            "sourceNonce": "00000000000000000000000000000000",
            "generation": 1,
            "byteLength": F245_A_MULTIPART_LEN,
            "representation": {
                "field": "wado-rs-instances",
                "boundary": "f245-wado-boundary",
            },
        });
        let refusal = serde_json::json!({"code": "InvalidValue"});

        let targets = ["/dicweb/instance", "/dicweb/instance?x"];
        for target in targets {
            for (case, valid) in cases.clone() {
                let listener =
                    std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
                let addr = listener.local_addr().map_err(|e| e.to_string())?;

                let mut client = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
                let mut server = listener.accept().map_err(|e| e.to_string())?.0;

                let header = format!(
                    "POST {target} HTTP/1.1\r\n\
                 Host: 127.0.0.1\r\n\
                 Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\n\
                 X-Wado-Study-Instance-UID: 2.25.1\r\n\
                 X-Wado-Series-Instance-UID: 2.25.2\r\n\
                 X-Wado-SOP-Instance-UID: {}\r\n\
                 X-Wado-Source-Nonce: 00000000000000000000000000000000\r\n\
                 X-Wado-Generation: 1\r\n\
                 Content-Length: {}\r\n\
                 Connection: close\r\n\
                 \r\n",
                    case,
                    fixture.len()
                );
                client
                    .write_all(header.as_bytes())
                    .map_err(|e| e.to_string())?;
                client.write_all(&fixture).map_err(|e| e.to_string())?;
                client
                    .shutdown(std::net::Shutdown::Write)
                    .map_err(|e| e.to_string())?;

                let mut request = match read_request(&mut server, &mut Vec::new(), 0, &viewer) {
                    Ok(request) => request,
                    Err(ReadStop::Reply(reply)) => {
                        return Err(format!("unexpected refusal reply: status {}", reply.status));
                    }
                    Err(ReadStop::Io(e)) => return Err(e.to_string()),
                    Err(ReadStop::CleanClose) => return Err("unexpected clean close".to_string()),
                };

                if request.body != fixture {
                    return Err("request body mismatch".to_string());
                }

                let mut charge = BodyCharge {
                    viewer: &viewer,
                    bytes: request.body_charge,
                    counted: request.body_counted,
                    slot: request.body_slot.take(),
                };

                let (reply, _home) = route(&viewer, request, None, &mut charge);
                drop(charge);

                if viewer.memory_census().inflight != 0 {
                    return Err("inflight not zero after charge drop".to_string());
                }

                let expected_status: u16 = if valid { 200 } else { 422 };

                if reply.status != expected_status {
                    return Err(format!(
                        "status mismatch: {} != {}",
                        reply.status, expected_status
                    ));
                }
                if reply.content_type != "application/json" {
                    return Err(format!("content_type mismatch: {}", reply.content_type));
                }
                if reply.error.is_some() {
                    return Err("unexpected error field".to_string());
                }

                let parsed: serde_json::Value =
                    serde_json::from_slice(&reply.body).map_err(|e| e.to_string())?;

                if valid {
                    if parsed != success {
                        return Err(format!("body mismatch: {} != {}", parsed, success));
                    }
                } else if parsed != refusal {
                    return Err(format!("body mismatch: {} != {}", parsed, refusal));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn f245_dicweb_route_reader_refusals_are_closed() -> Result<(), String> {
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });

        let expected_json: &[u8] = br#"{"code":"InvalidRequest"}"#;

        let mut cases: Vec<(Vec<u8>, bool)> = vec![
        // (1) recognized native POST /dicweb/qido missing Content-Length
        (
            b"POST /dicweb/qido HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Type: application/dicom+json\r\n\
              X-Qido-Level: study\r\n\
              X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n\
              X-Qido-Generation: 1\r\n\
              Connection: close\r\n\
              \r\n"
                .to_vec(),
            true,
        ),
        // (2) recognized native POST /dicweb/instance missing Content-Length
        (
            b"POST /dicweb/instance HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\n\
              X-Wado-Study-Instance-UID: 2.25.1\r\n\
              X-Wado-Series-Instance-UID: 2.25.2\r\n\
              X-Wado-SOP-Instance-UID: 2.25.3\r\n\
              X-Wado-Source-Nonce: 00000000000000000000000000000000\r\n\
              X-Wado-Generation: 1\r\n\
              Connection: close\r\n\
              \r\n"
                .to_vec(),
            true,
        ),
        // query target variants of the missing Content-Length refusals
        (
            b"POST /dicweb/qido?x HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Type: application/dicom+json\r\n\
              X-Qido-Level: study\r\n\
              X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n\
              X-Qido-Generation: 1\r\n\
              Connection: close\r\n\
              \r\n"
                .to_vec(),
            true,
        ),
        (
            b"POST /dicweb/instance?x HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\n\
              X-Wado-Study-Instance-UID: 2.25.1\r\n\
              X-Wado-Series-Instance-UID: 2.25.2\r\n\
              X-Wado-SOP-Instance-UID: 2.25.3\r\n\
              X-Wado-Source-Nonce: 00000000000000000000000000000000\r\n\
              X-Wado-Generation: 1\r\n\
              Connection: close\r\n\
              \r\n"
                .to_vec(),
            true,
        ),
        // (3) native QIDO with Content-Length: 2 but only 1 body byte then EOF
        (
            b"POST /dicweb/qido HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Type: application/dicom+json\r\n\
              X-Qido-Level: study\r\n\
              X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n\
              X-Qido-Generation: 1\r\n\
              Content-Length: 2\r\n\
              Connection: close\r\n\
              \r\n"
                .to_vec(),
            true,
        ),
        // (4) native instance with Content-Length: 2 but only 1 body byte then EOF
        (
            b"POST /dicweb/instance HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\n\
              X-Wado-Study-Instance-UID: 2.25.1\r\n\
              X-Wado-Series-Instance-UID: 2.25.2\r\n\
              X-Wado-SOP-Instance-UID: 2.25.3\r\n\
              X-Wado-Source-Nonce: 00000000000000000000000000000000\r\n\
              X-Wado-Generation: 1\r\n\
              Content-Length: 2\r\n\
              Connection: close\r\n\
              \r\n"
                .to_vec(),
            true,
        ),
    ];

        // (5) valid native QIDO request-line but non-UTF8 byte in an irrelevant header
        {
            let mut header = b"POST /dicweb/qido HTTP/1.1\r\n\
                           Host: 127.0.0.1\r\n"
                .to_vec();
            header.extend_from_slice(b"X-Irrelevant: ");
            header.push(0xff);
            header.extend_from_slice(b"\r\nContent-Length: 2\r\nConnection: close\r\n\r\n");
            cases.push((header, true));
        }

        for (header, native) in cases {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let addr = listener.local_addr().map_err(|e| e.to_string())?;

            let mut client = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
            let mut server = listener.accept().map_err(|e| e.to_string())?.0;
            server
                .set_read_timeout(Some(std::time::Duration::from_secs(2)))
                .map_err(|e| e.to_string())?;

            client.write_all(&header).map_err(|e| e.to_string())?;

            // (3) and (4): declared length 2, deliver only 1 body byte then EOF
            if header.windows(17).any(|w| w == b"Content-Length: 2") {
                client.write_all(b"x").map_err(|e| e.to_string())?;
            }

            client
                .shutdown(std::net::Shutdown::Write)
                .map_err(|e| e.to_string())?;

            let reply = match read_request(&mut server, &mut Vec::new(), 0, &viewer) {
                Err(ReadStop::Reply(reply)) => reply,
                Ok(_) => return Err("expected refusal reply, got Ok".to_string()),
                Err(ReadStop::Io(e)) => return Err(format!("unexpected io stop: {}", e)),
                Err(ReadStop::CleanClose) => return Err("unexpected clean close".to_string()),
            };

            if reply.status != 400 {
                return Err(format!("status mismatch: {} != 400", reply.status));
            }
            if reply.error.is_some() {
                return Err("unexpected error field".to_string());
            }
            if reply.body != expected_json {
                return Err(format!(
                    "body mismatch: {:?} != {:?}",
                    reply.body, expected_json
                ));
            }
            if reply.content_type != "application/json" {
                return Err(format!("content_type mismatch: {}", reply.content_type));
            }

            if viewer.memory_census().inflight != 0 {
                return Err("inflight not zero after read refusal".to_string());
            }

            if !native {
                return Err("case flagged non-native in native refusal loop".to_string());
            }
        }

        // Legacy /file short body keeps the old text reply contract.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;

        let mut client = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
        let mut server = listener.accept().map_err(|e| e.to_string())?.0;
        server
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .map_err(|e| e.to_string())?;

        client
            .write_all(
                b"POST /file HTTP/1.1\r\n\
              Host: 127.0.0.1\r\n\
              Content-Length: 2\r\n\
              Connection: close\r\n\
              \r\n",
            )
            .map_err(|e| e.to_string())?;
        client.write_all(b"x").map_err(|e| e.to_string())?;
        client
            .shutdown(std::net::Shutdown::Write)
            .map_err(|e| e.to_string())?;

        let reply = match read_request(&mut server, &mut Vec::new(), 0, &viewer) {
            Err(ReadStop::Reply(reply)) => reply,
            Ok(_) => return Err("expected legacy refusal reply, got Ok".to_string()),
            Err(ReadStop::Io(e)) => return Err(format!("unexpected io stop: {}", e)),
            Err(ReadStop::CleanClose) => return Err("unexpected clean close".to_string()),
        };

        if reply.status != 400 {
            return Err(format!("legacy status mismatch: {} != 400", reply.status));
        }
        if reply.content_type != "text/plain; charset=utf-8" {
            return Err(format!(
                "legacy content_type mismatch: {}",
                reply.content_type
            ));
        }
        if reply.error != Some("length") {
            return Err(format!("legacy error mismatch: {:?}", reply.error));
        }
        if reply.body != b"the preview request ended early" {
            return Err(format!("legacy body mismatch: {:?}", reply.body));
        }

        if viewer.memory_census().inflight != 0 {
            return Err("inflight not zero after legacy read refusal".to_string());
        }

        Ok(())
    }

    #[test]
    fn f245_dicweb_route_native_target_classification() -> Result<(), String> {
        let checks: Vec<(&str, bool)> = vec![
            ("/dicweb/qido", true),
            ("/dicweb/qido?x", true),
            ("/dicweb/instance", true),
            ("/dicweb/instance?x", true),
            ("/dicweb/qidox?x", false),
            ("/dicweb/instanceevil?x", false),
            ("/dicweb/qido/extra?x", false),
        ];
        for (request_line, expected) in checks {
            let line = format!("POST {request_line} HTTP/1.1");
            if native_dicweb_post(&line) != expected {
                return Err(format!("classification mismatch for {}", request_line));
            }
        }
        if native_dicweb_post("GET /dicweb/qido HTTP/1.1") {
            return Err("GET must not be native".to_string());
        }
        Ok(())
    }
    #[test]
    fn f245_dicweb_route_serialized_reply_limit() {
        let inner = DICWEB_JSON_LIMIT - 2;
        let value = serde_json::Value::String("x".repeat(inner));
        let reply = dicweb_json_reply(&value);
        assert_eq!(reply.status, 200);
        assert_eq!(reply.content_type, "application/json");
        assert_eq!(reply.error, None);
        assert_eq!(reply.body.len(), 16 * 1024 * 1024);
        let decoded = serde_json::from_slice::<serde_json::Value>(&reply.body).ok();
        assert_eq!(decoded, Some(value));

        let value = serde_json::Value::String("x".repeat(DICWEB_JSON_LIMIT - 1));
        let reply = dicweb_json_reply(&value);
        assert_eq!(reply.status, 413);
        assert_eq!(reply.content_type, "application/json");
        assert_eq!(reply.error, None);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&reply.body).ok(),
            Some(serde_json::json!({"code":"AllocationRefused"}))
        );
    }

    #[test]
    fn f245_dicweb_route_closed_refusal_codes() {
        let expected = [
            (DicwebRefusal::InvalidRequest, 400, "InvalidRequest"),
            (DicwebRefusal::AllocationRefused, 413, "AllocationRefused"),
            (DicwebRefusal::ContentType, 415, "ContentType"),
            (DicwebRefusal::InvalidValue, 422, "InvalidValue"),
            (DicwebRefusal::HttpStatus, 503, "HttpStatus"),
        ];
        for (error, status, code) in expected {
            let reply = dicweb_refusal_reply(error);
            assert_eq!(reply.status, status);
            assert_eq!(reply.content_type, "application/json");
            assert_eq!(reply.error, None);
            assert_eq!(
                serde_json::from_slice::<serde_json::Value>(&reply.body).ok(),
                Some(serde_json::json!({ "code": code }))
            );
        }
    }

    #[test]
    fn f245_dicweb_route_qido_success_refusal_retry() -> Result<(), String> {
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });

        let cases: Vec<(&[u8], bool, serde_json::Value)> = vec![
            (
                b"[] ",
                true,
                serde_json::json!({
                    "level": "study",
                    "rows": [],
                    "capturedScope": {},
                    "sourceNonce": "00000000000000000000000000000000",
                    "generation": 1,
                    "rawBodySha256": "f223e84f7ea456ba7472aea4c56e9f658053cf12c504eb03a51f0e80c905c55c"
                }),
            ),
            (b"[", false, serde_json::json!({"code": "InvalidValue"})),
            (
                b"[] ",
                true,
                serde_json::json!({
                    "level": "study",
                    "rows": [],
                    "capturedScope": {},
                    "sourceNonce": "00000000000000000000000000000000",
                    "generation": 1,
                    "rawBodySha256": "f223e84f7ea456ba7472aea4c56e9f658053cf12c504eb03a51f0e80c905c55c"
                }),
            ),
        ];

        let targets = ["/dicweb/qido", "/dicweb/qido?x"];
        for target in targets {
            for (body, valid, expected) in cases.clone() {
                let listener =
                    std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
                let addr = listener.local_addr().map_err(|e| e.to_string())?;

                let mut client = std::net::TcpStream::connect(addr).map_err(|e| e.to_string())?;
                let mut server = listener.accept().map_err(|e| e.to_string())?.0;

                let header = format!(
                    "POST {target} HTTP/1.1\r\n\
             Host: 127.0.0.1\r\n\
             Content-Type: application/dicom+json\r\n\
             X-Qido-Level: study\r\n\
             X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n\
             X-Qido-Generation: 1\r\n\
             Content-Length: {}\r\n\
             Connection: close\r\n\
             \r\n",
                    body.len()
                );
                client
                    .write_all(header.as_bytes())
                    .map_err(|e| e.to_string())?;
                client.write_all(body).map_err(|e| e.to_string())?;
                client
                    .shutdown(std::net::Shutdown::Write)
                    .map_err(|e| e.to_string())?;

                let mut request = match read_request(&mut server, &mut Vec::new(), 0, &viewer) {
                    Ok(request) => request,
                    Err(ReadStop::Reply(reply)) => {
                        return Err(format!("unexpected refusal reply: status {}", reply.status));
                    }
                    Err(ReadStop::Io(e)) => return Err(e.to_string()),
                    Err(ReadStop::CleanClose) => return Err("unexpected clean close".to_string()),
                };

                if request.body != body {
                    return Err("request body mismatch".to_string());
                }

                let mut charge = BodyCharge {
                    viewer: &viewer,
                    bytes: request.body_charge,
                    counted: request.body_counted,
                    slot: request.body_slot.take(),
                };

                let (reply, _home) = route(&viewer, request, None, &mut charge);
                drop(charge);

                if viewer.memory_census().inflight != 0 {
                    return Err("inflight not zero after charge drop".to_string());
                }

                let expected_status: u16 = if valid { 200 } else { 422 };

                if reply.status != expected_status {
                    return Err(format!(
                        "status mismatch: {} != {}",
                        reply.status, expected_status
                    ));
                }
                if reply.content_type != "application/json" {
                    return Err(format!("content_type mismatch: {}", reply.content_type));
                }
                if reply.error.is_some() {
                    return Err("unexpected error field".to_string());
                }

                let parsed: serde_json::Value =
                    serde_json::from_slice(&reply.body).map_err(|e| e.to_string())?;

                if parsed != expected {
                    return Err(format!("body mismatch: {} != {}", parsed, expected));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn parse_instance_request_headers_full_valid_metadata_succeeds() {
        let valid = "POST /dicweb/instance HTTP/1.1\r\nContent-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\nX-Wado-Study-Instance-UID:2.25.1\r\nX-Wado-Series-Instance-UID:2.25.2\r\nX-Wado-SOP-Instance-UID:2.25.3\r\nX-Wado-Source-Nonce:00000000000000000000000000000000\r\nX-Wado-Generation:1\r\n\r\n";
        assert_eq!(
            parse_instance_request_headers(valid),
            Ok(InstanceRequestHeaders {
                identity: crate::dicomweb::InstanceIdentity {
                    study_uid: "2.25.1".to_string(),
                    series_uid: "2.25.2".to_string(),
                    instance_uid: "2.25.3".to_string(),
                },
                source_nonce: "00000000000000000000000000000000".to_string(),
                generation: 1,
                boundary: "f245-wado-boundary".to_string(),
            })
        );
        let canonical_max =
            valid.replace("X-Wado-Generation:1", "X-Wado-Generation:9007199254740991");
        assert_eq!(
            parse_instance_request_headers(&canonical_max),
            Ok(InstanceRequestHeaders {
                identity: crate::dicomweb::InstanceIdentity {
                    study_uid: "2.25.1".to_string(),
                    series_uid: "2.25.2".to_string(),
                    instance_uid: "2.25.3".to_string(),
                },
                source_nonce: "00000000000000000000000000000000".to_string(),
                generation: 9007199254740991,
                boundary: "f245-wado-boundary".to_string(),
            })
        );
    }

    #[test]
    fn parse_instance_request_headers_single_fault_variants_fail() {
        let valid = "POST /dicweb/instance HTTP/1.1\r\nContent-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\nX-Wado-Study-Instance-UID:2.25.1\r\nX-Wado-Series-Instance-UID:2.25.2\r\nX-Wado-SOP-Instance-UID:2.25.3\r\nX-Wado-Source-Nonce:00000000000000000000000000000000\r\nX-Wado-Generation:1\r\n\r\n";
        assert_eq!(
            parse_instance_request_headers(valid),
            Ok(InstanceRequestHeaders {
                identity: crate::dicomweb::InstanceIdentity {
                    study_uid: "2.25.1".to_string(),
                    series_uid: "2.25.2".to_string(),
                    instance_uid: "2.25.3".to_string(),
                },
                source_nonce: "00000000000000000000000000000000".to_string(),
                generation: 1,
                boundary: "f245-wado-boundary".to_string(),
            })
        );
        let no_content_type = valid.replace("Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\n", "");
        assert_eq!(
            parse_instance_request_headers(&no_content_type),
            Err(DicwebHeaderError::ContentType)
        );
        let duplicate_content_type = valid.replace("X-Wado-Study-Instance-UID:2.25.1", "Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\nX-Wado-Study-Instance-UID:2.25.1");
        assert_eq!(
            parse_instance_request_headers(&duplicate_content_type),
            Err(DicwebHeaderError::ContentType)
        );
        let wrong_media_type = valid.replace(
            "multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"",
            "application/json",
        );
        assert_eq!(
            parse_instance_request_headers(&wrong_media_type),
            Err(DicwebHeaderError::ContentType)
        );
        let no_study_uid = valid.replace("X-Wado-Study-Instance-UID:2.25.1\r\n", "");
        assert_eq!(
            parse_instance_request_headers(&no_study_uid),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let no_series_uid = valid.replace("X-Wado-Series-Instance-UID:2.25.2\r\n", "");
        assert_eq!(
            parse_instance_request_headers(&no_series_uid),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let no_sop_uid = valid.replace("X-Wado-SOP-Instance-UID:2.25.3\r\n", "");
        assert_eq!(
            parse_instance_request_headers(&no_sop_uid),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let malformed_study_uid = valid.replace("2.25.1", "2..25.1");
        assert_eq!(
            parse_instance_request_headers(&malformed_study_uid),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let duplicate_sop_uid = valid.replace(
            "X-Wado-Generation:1",
            "X-Wado-SOP-Instance-UID:2.25.3\r\nX-Wado-Generation:1",
        );
        assert_eq!(
            parse_instance_request_headers(&duplicate_sop_uid),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let nonce_uppercase = valid.replace(
            "00000000000000000000000000000000",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        );
        assert_eq!(
            parse_instance_request_headers(&nonce_uppercase),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let nonce_short = valid.replace(
            "00000000000000000000000000000000",
            "0000000000000000000000000000000",
        );
        assert_eq!(
            parse_instance_request_headers(&nonce_short),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let generation_leading_zero = valid.replace("X-Wado-Generation:1", "X-Wado-Generation:01");
        assert_eq!(
            parse_instance_request_headers(&generation_leading_zero),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let generation_plus_one = valid.replace("X-Wado-Generation:1", "X-Wado-Generation:+1");
        assert_eq!(
            parse_instance_request_headers(&generation_plus_one),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let generation_overflow =
            valid.replace("X-Wado-Generation:1", "X-Wado-Generation:9007199254740992");
        assert_eq!(
            parse_instance_request_headers(&generation_overflow),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let qido_nonce_name = valid.replace("X-Wado-Source-Nonce:", "X-Qido-Source-Nonce:");
        assert_eq!(
            parse_instance_request_headers(&qido_nonce_name),
            Err(DicwebHeaderError::InvalidRequest)
        );
        let qido_generation_name = valid.replace("X-Wado-Generation:", "X-Qido-Generation:");
        assert_eq!(
            parse_instance_request_headers(&qido_generation_name),
            Err(DicwebHeaderError::InvalidRequest)
        );
    }

    use crate::held::{GREY_CAP, N_MAX_PIXELS};

    /// A root holding `packages/core/dist/index.js` and its test fixtures.
    fn library_root(name: &str) -> Result<std::path::PathBuf, String> {
        let root = std::env::temp_dir().join(format!("ocelli-f213-{name}-{}", std::process::id()));
        let dist = root.join("packages/core/dist");
        std::fs::create_dir_all(&dist).map_err(|error| error.to_string())?;
        std::fs::write(dist.join("index.js"), b"export const index = 1;\n")
            .map_err(|error| error.to_string())?;
        std::fs::write(dist.join("index.test.js"), b"export const test = 1;\n")
            .map_err(|error| error.to_string())?;
        std::fs::write(dist.join("other.js"), b"export const other = 1;\n")
            .map_err(|error| error.to_string())?;
        std::fs::write(root.join("packages/core/x.js"), b"export const x = 1;\n")
            .map_err(|error| error.to_string())?;
        Ok(root)
    }

    #[test]
    fn one_file_post_parses_and_builds_its_planes_once() -> Result<(), String> {
        // Review pass 4, D1. The scan reply and the kept replies come from
        // one parse, so a whole `POST /file` of a per-frame multiframe
        // projects the metadata once and builds the plane list once.
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });
        let uid = "2.25.213101";
        let body = crate::preview::tests::per_frame_file_as(12, uid);
        let capacity = body.capacity();
        let mut charge = BodyCharge {
            viewer: &viewer,
            bytes: capacity,
            counted: false,
            slot: None,
        };
        let reply = file_route(
            &viewer,
            Request {
                method: "POST".to_owned(),
                path: "/file".to_owned(),
                body,
                frame: FrameRequest::default(),
                file_id: None,
                display: DisplayHeaders::default(),
                page: None,
                compare_hold: None,
                points: PointsHeader::Absent,
                shape: None,
                region: None,
                dicweb: None,
                slide_media: None,
                video_reply: None,
                close: true,
                body_charge: capacity,
                body_counted: false,
                body_slot: None,
            },
            &mut charge,
        );
        let work = crate::preview::inspect_work(uid);
        if reply.status != 200 || viewer.kept_bytes() == 0 {
            return Err(format!(
                "the post answered {} and kept nothing",
                reply.status
            ));
        }
        if work != (1, 1) {
            return Err(format!(
                "one post projected and built planes {work:?} times"
            ));
        }
        Ok(())
    }

    #[test]
    fn a_pooled_file_post_parses_and_builds_its_planes_once() -> Result<(), String> {
        // Review pass 5, S1. The process server runs every bodied post on a
        // decode worker. The counter is read across threads, so this sees the
        // worker's work, through the shipping `Viewer::server` and a socket.
        let uid = "2.25.213102";
        let body = crate::preview::tests::per_frame_file_as(12, uid);
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::server(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        }));
        let served = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, served);
        });
        let mut stream = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        let mut request = format!(
            "POST /file HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        request.extend_from_slice(&body);
        stream
            .write_all(&request)
            .map_err(|error| error.to_string())?;
        let mut reply = Vec::new();
        stream
            .read_to_end(&mut reply)
            .map_err(|error| error.to_string())?;
        if !reply.starts_with(b"HTTP/1.1 200 ") || viewer.kept_bytes() == 0 {
            return Err("the pooled post was refused or kept nothing".to_owned());
        }
        let work = crate::preview::inspect_work(uid);
        if work != (1, 1) {
            return Err(format!(
                "one pooled post projected and built planes {work:?} times"
            ));
        }
        Ok(())
    }

    type ParsedReply = (String, Vec<(String, String)>, Vec<u8>);

    fn parse_reply(reply: Vec<u8>) -> Result<ParsedReply, String> {
        let separator = b"\r\n\r\n";
        let split = reply
            .windows(separator.len())
            .position(|window| window == separator)
            .ok_or_else(|| "no header body separator".to_owned())?;
        let head = reply
            .get(..split)
            .ok_or_else(|| "invalid header split".to_owned())?;
        let head = String::from_utf8(head.to_vec()).map_err(|error| error.to_string())?;
        let body = reply
            .get(split + separator.len()..)
            .ok_or_else(|| "invalid body split".to_owned())?
            .to_vec();
        let mut lines = head.split("\r\n");
        let status = lines.next().unwrap_or("").to_owned();
        let headers = lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        Ok((status, headers, body))
    }

    fn get_once(addr: std::net::SocketAddr, path: &str) -> Result<ParsedReply, String> {
        let mut stream = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        let request = format!(
            "GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
            path
        );
        stream
            .write_all(request.as_bytes())
            .map_err(|error| error.to_string())?;
        let mut reply = Vec::new();
        stream
            .read_to_end(&mut reply)
            .map_err(|error| error.to_string())?;
        parse_reply(reply)
    }

    fn post_once(
        addr: std::net::SocketAddr,
        path: &str,
        headers: &str,
        body: &[u8],
    ) -> Result<ParsedReply, String> {
        let mut stream = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        let request = format!(
            "POST {} HTTP/1.1\r\nHost: 127.0.0.1\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n",
            path,
            headers,
            body.len()
        );
        stream
            .write_all(request.as_bytes())
            .map_err(|error| error.to_string())?;
        stream.write_all(body).map_err(|error| error.to_string())?;
        let mut reply = Vec::new();
        stream
            .read_to_end(&mut reply)
            .map_err(|error| error.to_string())?;
        parse_reply(reply)
    }

    fn context_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
        headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn collaboration_config_accepts_only_exact_secure_or_loopback_origins() {
        for origin in [
            "https://rooms.example:8443",
            "http://127.0.0.1:4317",
            "http://localhost:4317",
        ] {
            assert_eq!(
                super::collaboration_origin(origin).ok().as_deref(),
                Some(origin)
            );
        }
        for invalid in [
            "https://rooms.example/",
            "https://rooms.example/api",
            "https://user@rooms.example",
            "https://rooms.example?key=1",
            "http://rooms.example",
        ] {
            assert!(super::collaboration_origin(invalid).is_err(), "{invalid}");
        }
    }

    #[test]
    fn configured_context_serves_config_and_the_configured_main_policy_only_on_the_image_page()
    -> Result<(), String> {
        let config = match crate::dicomweb::viewer_dicomweb_config_from_pair(
            Some("https://pacs.example:8443/dicom-web"),
            Some("https://pacs.example:8443/wado"),
        ) {
            Ok(Some(config)) => config,
            Ok(None) => return Err("the pair produced no config".to_owned()),
            Err(error) => return Err(error.to_string()),
        };
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let served = Arc::new(ServeContext::configured(
            Arc::new(Viewer::server(ViewerConfig {
                cache_bytes: 1024 * 1024,
            })),
            Some(config),
            Some(String::from("https://rooms.example")),
        ));
        std::thread::spawn(move || {
            let _ = serve_on_in(listener, served);
        });
        let (_, _, config_body) = get_once(addr, "/dicweb/config")?;
        let config_json: serde_json::Value =
            serde_json::from_slice(&config_body).map_err(|error| error.to_string())?;
        if config_json
            != serde_json::json!({
                "studiesServiceUrl": "https://pacs.example:8443/dicom-web",
                "wadoUriUrl": "https://pacs.example:8443/wado",
            })
        {
            return Err("the dicomweb config did not match the pair".to_owned());
        }
        let (status, _, room_body) = get_once(addr, "/collaboration/config")?;
        if !status.starts_with("HTTP/1.1 200") || room_body != br#""https://rooms.example""# {
            return Err("the collaboration config did not match the configured origin".to_owned());
        }

        for path in ["/", "/index.html"] {
            let (status, headers, _) = get_once(addr, path)?;
            if !status.starts_with("HTTP/1.1 200") {
                return Err(format!("{path} was not served"));
            }
            let policy = context_header(&headers, "Content-Security-Policy")
                .ok_or_else(|| format!("{path} had no policy"))?;
            let expected = crate::csp::configured_main_policy(
                PAGE,
                &[
                    String::from("https://pacs.example:8443"),
                    String::from("https://rooms.example"),
                ],
                true,
            );
            if policy != expected {
                return Err(format!("{path} did not serve the configured main policy"));
            }
        }
        for (path, page) in [("/use", USE_PAGE), ("/more", MORE)] {
            let (status, headers, _) = get_once(addr, path)?;
            if !status.starts_with("HTTP/1.1 200") {
                return Err(format!("{path} was not served"));
            }
            let policy = context_header(&headers, "Content-Security-Policy")
                .ok_or_else(|| format!("{path} had no policy"))?;
            if policy != crate::csp::page_policy(page) {
                return Err(format!("{path} policy was not the page policy"));
            }
        }
        Ok(())
    }

    #[test]
    fn local_serve_on_has_no_remote_routes_and_the_cached_main_policy() -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::server(ViewerConfig {
            cache_bytes: 1024 * 1024,
        }));
        let served = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, served);
        });
        // The unconfigured config probe answers with a JSON null body, so a
        // page load never logs a missing route for it.
        let (status, headers, body) = get_once(addr, "/dicweb/config")?;
        if !status.starts_with("HTTP/1.1 200") {
            return Err("the config probe was not answered".to_owned());
        }
        let content_type = context_header(&headers, "Content-Type")
            .ok_or_else(|| "the config probe had no content type".to_owned())?;
        if content_type != "application/json" {
            return Err("the config probe was not json".to_owned());
        }
        if body != b"null" {
            return Err("the unconfigured config probe was not a JSON null body".to_owned());
        }
        let (status, _, body) = get_once(addr, "/collaboration/config")?;
        if !status.starts_with("HTTP/1.1 200") || body != b"null" {
            return Err("the unconfigured collaboration config was not JSON null".to_owned());
        }
        // The native DICOMweb POST routes do not exist without a configured
        // service, so the native parser is not reachable in local-only mode.
        // The headers are the valid forms, so the refusal is the missing
        // configuration and not a malformed request.
        let qido_headers = "Content-Type: application/dicom+json\r\nX-Qido-Level: study\r\nX-Qido-Source-Nonce: 00000000000000000000000000000000\r\nX-Qido-Generation: 1\r\n";
        let instance_headers = "Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\nX-Wado-Study-Instance-UID: 2.25.1\r\nX-Wado-Series-Instance-UID: 2.25.2\r\nX-Wado-SOP-Instance-UID: 2.25.3\r\nX-Wado-Source-Nonce: 00000000000000000000000000000000\r\nX-Wado-Generation: 1\r\n";
        for (path, headers) in [
            ("/dicweb/qido", qido_headers),
            ("/dicweb/instance", instance_headers),
        ] {
            let (status, _, body) = post_once(addr, path, headers, b"[]")?;
            if !status.starts_with("HTTP/1.1 404") {
                return Err(format!("{path} existed without configuration"));
            }
            if body != b"not found" {
                return Err(format!("{path} was not the missing route reply"));
            }
        }
        let (_, headers, _) = get_once(addr, "/")?;
        let policy = context_header(&headers, "Content-Security-Policy")
            .ok_or_else(|| "no policy on /".to_owned())?;
        if policy != crate::csp::document_page_policy(PAGE) {
            return Err("the local server did not serve the cached main policy".to_owned());
        }
        Ok(())
    }

    #[test]
    fn library_routes_serve_only_listed_modules() -> Result<(), String> {
        // AC16. Only a name in `LIBRARY_FILES` is read, from a fixed
        // directory under the root. The request never supplies a directory.
        // F-330 retired the dcmjs asset, so `/lib/dcmjs.js` is a plain 404.
        let root = library_root("routes")?;
        let checked = (|| {
            let reply = library_reply(&root, "/lib/ocelli-core/index.js", false);
            if reply.status != 200
                || reply.content_type != "text/javascript; charset=utf-8"
                || reply.bytes() != b"export const index = 1;\n"
            {
                return Err(format!(
                    "/lib/ocelli-core/index.js answered {}",
                    reply.status
                ));
            }
            for path in [
                "/lib/ocelli-core/../x.js",
                "/lib/ocelli-core/index.test.js",
                "/lib/ocelli-core/other.js",
                "/lib/ocelli-core/index",
                "/lib/ocelli-core/",
                "/lib/other.js",
                "/lib/dcmjs.js",
                "/lib/dcmjs.es.js",
            ] {
                let reply = library_reply(&root, path, false);
                if reply.status != 404 || reply.error.is_some() {
                    return Err(format!(
                        "{path} answered {} {:?}",
                        reply.status, reply.error
                    ));
                }
            }
            // A listed name the build did not write is the library error,
            // so the page can say the build is missing.
            let absent = LIBRARY_FILES
                .iter()
                .find(|name| **name != "index")
                .ok_or_else(|| "the list has one name".to_owned())?;
            let reply = library_reply(&root, &format!("/lib/ocelli-core/{absent}.js"), false);
            if reply.status != 404 || reply.error != Some("library") {
                return Err(format!("a missing {absent} answered {}", reply.status));
            }
            Ok(())
        })();
        std::fs::remove_dir_all(&root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn library_bytes_read_once_then_served_shared() -> Result<(), String> {
        // The served library set is read once and shared while the file is
        // unchanged: the same path requested twice drives one read through
        // the seam, and both replies carry the file's own bytes with the
        // unchanged content type. The listed index module's file was written
        // by `library_root` as "export const index = 1;\n", and that exact
        // content is the expected reply body. A rebuild of the file is
        // covered by `library_cache_revalidates_the_file_it_holds`.
        let root = library_root("cache-shared")?;
        let checked = (|| {
            let cache: std::sync::Mutex<LibraryBytes> =
                std::sync::Mutex::new(std::collections::HashMap::new());
            let reads = std::cell::RefCell::new(Vec::new());
            let counted = |file: &std::path::Path| {
                reads.borrow_mut().push(file.to_path_buf());
                std::fs::read(file)
            };
            let served = root.join("packages/core/dist/index.js");
            let body = b"export const index = 1;\n";
            for _ in 0..2 {
                let reply = library_reply_through(
                    &cache,
                    &root,
                    "/lib/ocelli-core/index.js",
                    false,
                    &counted,
                );
                if reply.status != 200
                    || reply.content_type != "text/javascript; charset=utf-8"
                    || reply.bytes() != body
                {
                    return Err(format!("index answered {}", reply.status));
                }
            }
            if reads.borrow().as_slice() != [served.as_path()] {
                return Err(format!(
                    "two requests drove {} reads, expected one read of the resolved dist path",
                    reads.borrow().len()
                ));
            }
            let held = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if held.len() != 1 || !held.contains_key(&served) {
                return Err("the cache does not hold exactly the resolved file".to_owned());
            }
            drop(held);
            // The file is rebuilt with a different length. The stat
            // differs from the entry, so the cache re-reads the file,
            // replaces the entry and serves the new bytes, as before the
            // cache. Hand-counted: "export const index = 22;\n" is 25
            // bytes, one longer than the cached 24.
            let rebuilt = b"export const index = 22;\n";
            std::fs::write(&served, rebuilt).map_err(|e| e.to_string())?;
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &counted);
            if reply.status != 200 || reply.bytes() != rebuilt {
                return Err("a rebuilt file was not served fresh".to_owned());
            }
            if reads.borrow().len() != 2 {
                return Err(format!(
                    "a rebuilt file drove {} reads, expected the re-read",
                    reads.borrow().len()
                ));
            }
            let held = cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if held.len() != 1 || !held.contains_key(&served) {
                return Err("a re-read added a second entry".to_owned());
            }
            Ok(())
        })();
        std::fs::remove_dir_all(&root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn library_cache_revalidates_the_file_it_holds() -> Result<(), String> {
        // The S49 rssfix ruling: every request stats the resolved file, and
        // the cached entry is re-read and replaced when the stat's length
        // or modification time differs from the entry's, so a rebuild while
        // the viewer runs is served fresh. A metadata error falls back to
        // the old uncached read for that request, and an unchanged file is
        // read once across requests. The modification times are set
        // explicitly with `FileTimes`, never by sleeping, so the rows do
        // not depend on the clock. Hand-counted lengths: "export const
        // index = 1;\n" is 24 bytes, "= 1234;\n" and "= 4321;\n" are 27,
        // and "= 5;\n" is 24, so the same-length row keeps the length the
        // entry holds and the last length row changes it under an unchanged
        // time.
        let root = library_root("cache-revalidate")?;
        let checked = (|| {
            let cache: std::sync::Mutex<LibraryBytes> =
                std::sync::Mutex::new(std::collections::HashMap::new());
            let reads = std::cell::RefCell::new(Vec::new());
            let counted = |file: &std::path::Path| {
                reads.borrow_mut().push(file.to_path_buf());
                std::fs::read(file)
            };
            let served = root.join("packages/core/dist/index.js");
            let set_mtime = |seconds: u64| -> Result<(), String> {
                let file = std::fs::File::options()
                    .write(true)
                    .open(&served)
                    .map_err(|error| error.to_string())?;
                file.set_times(std::fs::FileTimes::new().set_modified(
                    std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds),
                ))
                .map_err(|error| error.to_string())
            };
            let served_bytes = |row: &str, reply: &Reply, expected: &[u8]| -> Result<(), String> {
                if reply.status != 200 {
                    return Err(format!("{row} answered {}", reply.status));
                }
                if reply.content_type != "text/javascript; charset=utf-8" {
                    return Err(format!("{row} answered {}", reply.content_type));
                }
                if reply.bytes() != expected {
                    return Err(format!("{row} served stale or wrong bytes"));
                }
                Ok(())
            };
            // The first request reads the file once.
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &counted);
            served_bytes("the first request", &reply, b"export const index = 1;\n")?;
            if reads.borrow().len() != 1 {
                return Err(format!(
                    "the first request drove {} reads, expected one",
                    reads.borrow().len()
                ));
            }
            // A rebuild with a different length is served fresh, whatever
            // its modification time.
            let rebuilt = b"export const index = 1234;\n";
            std::fs::write(&served, rebuilt).map_err(|e| e.to_string())?;
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &counted);
            served_bytes("the rebuilt length row", &reply, rebuilt)?;
            if reads.borrow().len() != 2 {
                return Err(format!(
                    "a different length drove {} reads, expected the re-read",
                    reads.borrow().len()
                ));
            }
            // A rebuild with the same length and an explicitly newer
            // modification time is served fresh too. "export const index =
            // 4321;\n" is also 27 bytes, and 1_900_000_000 is a fixed
            // instant after today, so only the time differs.
            let rebuilt = b"export const index = 4321;\n";
            std::fs::write(&served, rebuilt).map_err(|e| e.to_string())?;
            set_mtime(1_900_000_000)?;
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &counted);
            served_bytes("the newer time row", &reply, rebuilt)?;
            if reads.borrow().len() != 3 {
                return Err(format!(
                    "a newer modification time drove {} reads, expected the re-read",
                    reads.borrow().len()
                ));
            }
            // Either difference is enough: the length changes back under an
            // unchanged modification time, and the file is still served
            // fresh. "export const index = 5;\n" is 24 bytes, against the
            // 27 the entry holds, and the time is set to the same fixed
            // instant the entry now holds.
            let rebuilt = b"export const index = 5;\n";
            std::fs::write(&served, rebuilt).map_err(|e| e.to_string())?;
            set_mtime(1_900_000_000)?;
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &counted);
            served_bytes("the equal time row", &reply, rebuilt)?;
            if reads.borrow().len() != 4 {
                return Err(format!(
                    "a different length under an equal time drove {} reads, expected the re-read",
                    reads.borrow().len()
                ));
            }
            // The unchanged file is read once across requests: two further
            // requests drive no read at all.
            for _ in 0..2 {
                let reply = library_reply_through(
                    &cache,
                    &root,
                    "/lib/ocelli-core/index.js",
                    false,
                    &counted,
                );
                served_bytes("the unchanged row", &reply, rebuilt)?;
            }
            if reads.borrow().len() != 4 {
                return Err(format!(
                    "unchanged requests drove {} reads, expected four",
                    reads.borrow().len()
                ));
            }
            // A metadata error falls back to the old uncached read for that
            // request. The file is gone, so the stat fails, and the seam
            // read stands in for a rebuild that answers: each request reads
            // once, so the second request reads again instead of serving
            // the first request's bytes.
            std::fs::remove_file(&served).map_err(|e| e.to_string())?;
            let fallback = |file: &std::path::Path| -> std::io::Result<Vec<u8>> {
                reads.borrow_mut().push(file.to_path_buf());
                Ok(b"export const rebuilt = 1;\n".to_vec())
            };
            for _ in 0..2 {
                let reply = library_reply_through(
                    &cache,
                    &root,
                    "/lib/ocelli-core/index.js",
                    false,
                    &fallback,
                );
                served_bytes(
                    "the metadata error row",
                    &reply,
                    b"export const rebuilt = 1;\n",
                )?;
            }
            if reads.borrow().len() != 6 {
                return Err(format!(
                    "a metadata error drove {} reads, expected one uncached read per request",
                    reads.borrow().len()
                ));
            }
            // A read error after a successful stat is not cached either:
            // the file is on disk, so the stat succeeds, and the seam read
            // stands in for a permission refusal or a file removed between
            // the stat and the read. The reply is the 404 with its error
            // code, the held entry keeps the bytes it already had, and the
            // next request through a working read serves the file. Hand
            // count: "export const index = 7;\n" is 24 bytes, the same
            // length the entry holds, so the recovery read is driven by the
            // fresh modification time alone.
            let rebuilt = b"export const index = 7;\n";
            std::fs::write(&served, rebuilt).map_err(|e| e.to_string())?;
            let failing = |file: &std::path::Path| -> std::io::Result<Vec<u8>> {
                reads.borrow_mut().push(file.to_path_buf());
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "the seam read refused",
                ))
            };
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &failing);
            if reply.status != 404 || reply.error != Some("library") {
                return Err(format!(
                    "a read error after a stat answered {} {:?}",
                    reply.status, reply.error
                ));
            }
            if reply.body
                != b"the library build is not on disk. Run npm run build -w @ocelli/core in the repository"
            {
                return Err("a read error after a stat did not name the library build".to_owned());
            }
            if reads.borrow().len() != 7 {
                return Err(format!(
                    "a read error after a stat drove {} reads, expected the one failed read",
                    reads.borrow().len()
                ));
            }
            match cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&served)
            {
                Some(LibraryEntry::File { bytes, .. })
                    if bytes.as_ref() == &b"export const index = 5;\n"[..] => {}
                _ => return Err("a failed read replaced the held entry".to_owned()),
            }
            let reply =
                library_reply_through(&cache, &root, "/lib/ocelli-core/index.js", false, &counted);
            served_bytes("the recovery row", &reply, rebuilt)?;
            if reads.borrow().len() != 8 {
                return Err(format!(
                    "the recovery request drove {} reads, expected the re-read",
                    reads.borrow().len()
                ));
            }
            Ok(())
        })();
        std::fs::remove_dir_all(&root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn mark_documents_is_served_from_the_shared_cache() -> Result<(), String> {
        // N1. The compiled-in marks script is served from the same shared
        // cache as the `/lib/` files instead of copied per request: the one
        // fixed route resolves to one static entry, no file is read through
        // the seam, the served bytes are the compiled-in script itself, and
        // two requests leave the map holding that one entry.
        let cache: std::sync::Mutex<LibraryBytes> =
            std::sync::Mutex::new(std::collections::HashMap::new());
        let reads = std::cell::RefCell::new(Vec::new());
        let counted = |file: &std::path::Path| {
            reads.borrow_mut().push(file.to_path_buf());
            std::fs::read(file)
        };
        for _ in 0..2 {
            let reply = library_reply_through(
                &cache,
                std::path::Path::new(""),
                "/mark-documents.mjs",
                false,
                &counted,
            );
            if reply.status != 200
                || reply.content_type != "text/javascript; charset=utf-8"
                || reply.bytes() != MARK_DOCUMENTS.as_bytes()
            {
                return Err(format!("/mark-documents.mjs answered {}", reply.status));
            }
        }
        if !reads.borrow().is_empty() {
            return Err("the static route drove a file read".to_owned());
        }
        let held = cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.len() != 1 || !held.contains_key(std::path::Path::new("/mark-documents.mjs")) {
            return Err("the static route never entered the shared cache".to_owned());
        }
        Ok(())
    }

    #[test]
    fn library_cache_refuses_outside_paths_and_never_caches_them() -> Result<(), String> {
        // The bound: only a path that resolves to a served file reaches the
        // map. Every refused path answers as before, drives no read through
        // the seam, and leaves the map empty, including a listed name whose
        // build is missing, which keeps its library error and is not cached.
        let root = library_root("cache-bound")?;
        let checked = (|| {
            let cache: std::sync::Mutex<LibraryBytes> =
                std::sync::Mutex::new(std::collections::HashMap::new());
            let reads = std::cell::RefCell::new(Vec::new());
            let counted = |file: &std::path::Path| {
                reads.borrow_mut().push(file.to_path_buf());
                std::fs::read(file)
            };
            for path in [
                "/lib/ocelli-core/index.test.js",
                "/lib/ocelli-core/other.js",
                "/lib/ocelli-core/../x.js",
                "/lib/ocelli-core/index",
                "/lib/other.js",
                "/lib/dcmjs.es.js",
            ] {
                let reply = library_reply_through(&cache, &root, path, false, &counted);
                if reply.status != 404 || reply.error.is_some() {
                    return Err(format!(
                        "{path} answered {} {:?} instead of the plain refusal",
                        reply.status, reply.error
                    ));
                }
                if !reads.borrow().is_empty() {
                    return Err(format!("{path} drove a read"));
                }
                if !cache
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .is_empty()
                {
                    return Err(format!("{path} entered the cache"));
                }
            }
            let absent = LIBRARY_FILES
                .iter()
                .find(|name| **name != "index")
                .ok_or_else(|| "the list has one name".to_owned())?;
            let reply = library_reply_through(
                &cache,
                &root,
                &format!("/lib/ocelli-core/{absent}.js"),
                false,
                &counted,
            );
            if reply.status != 404 || reply.error != Some("library") {
                return Err(format!("a missing {absent} answered {}", reply.status));
            }
            if reads.borrow().len() != 1 {
                return Err("the missing build was not read once".to_owned());
            }
            if !cache
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_empty()
            {
                return Err("a failed read was cached".to_owned());
            }
            Ok(())
        })();
        std::fs::remove_dir_all(&root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn native_c4_library_routes_include_video_closure_and_fixed_video_pair() -> Result<(), String> {
        let root = library_root("video-artifacts")?;
        let checked = (|| {
            for name in [
                "video",
                "video-dicomweb",
                "video-folder",
                "video-folder-page",
                "video-folder.worker",
                "video-outcome",
                "video-protocol",
                "video-query",
                "video.worker",
            ] {
                let bytes = format!("// synthetic native routing fixture {name}\n");
                std::fs::write(
                    root.join("packages/core/dist").join(format!("{name}.js")),
                    &bytes,
                )
                .map_err(|e| e.to_string())?;
                let reply = library_reply(&root, &format!("/lib/ocelli-core/{name}.js"), false);
                assert_eq!(reply.status, 200);
                assert_eq!(reply.content_type, "text/javascript; charset=utf-8");
                assert_eq!(reply.bytes(), bytes.as_bytes());
            }
            let video = root.join("crates/ocelli-wasm/pkg-video");
            std::fs::create_dir_all(&video).map_err(|e| e.to_string())?;
            for (name, mime, bytes) in [
                (
                    "ocelli_wasm.js",
                    "text/javascript; charset=utf-8",
                    b"// synthetic video glue route fixture".as_slice(),
                ),
                (
                    "ocelli_wasm_bg.wasm",
                    "application/wasm",
                    b"synthetic binary route fixture".as_slice(),
                ),
            ] {
                let path = format!("/lib/ocelli-video/{name}");
                let missing = library_reply(&root, &path, false);
                assert_eq!(missing.status, 404);
                assert_eq!(missing.error, Some("library"));
                assert!(
                    String::from_utf8_lossy(&missing.body).contains("bin/ocelli.sh wasm-video")
                );
                std::fs::write(video.join(name), bytes).map_err(|e| e.to_string())?;
                let reply = library_reply(&root, &path, false);
                assert_eq!(reply.status, 200);
                assert_eq!(reply.content_type, mime);
                assert_eq!(reply.bytes(), bytes);
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
        checked
    }

    /// A plain GET request for one fixed route, no headers the routes read.
    fn f202_worker_get_request(path: &str) -> Request {
        Request {
            method: "GET".to_owned(),
            path: path.to_owned(),
            body: Vec::new(),
            frame: FrameRequest::default(),
            file_id: None,
            display: DisplayHeaders::default(),
            page: None,
            compare_hold: None,
            points: PointsHeader::Absent,
            shape: None,
            region: None,
            dicweb: None,
            slide_media: None,
            video_reply: None,
            close: true,
            body_charge: 0,
            body_counted: false,
            body_slot: None,
        }
    }

    /// A root holding synthetic module builds under their
    /// fixed pkg directories. Plain non-DICOM fixture bytes only.
    fn f202_worker_asset_root(name: &str, built: bool) -> Result<std::path::PathBuf, String> {
        let root = std::env::temp_dir().join(format!(
            "ocelli-f202-worker-assets-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        if built {
            let render = root.join("crates/ocelli-wasm/pkg");
            let decode = root.join("crates/ocelli-wasm/pkg-decode");
            let volume = root.join("crates/ocelli-wasm/pkg-volume");
            let checks = root.join("crates/ocelli-wasm/pkg-checks");
            let waveform = root.join("crates/ocelli-wasm/pkg-waveform");
            std::fs::create_dir_all(&waveform).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&checks).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&render).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&decode).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&volume).map_err(|error| error.to_string())?;
            std::fs::write(
                render.join("ocelli_wasm.js"),
                b"// synthetic render glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                render.join("ocelli_wasm_bg.wasm"),
                b"synthetic render binary fixture",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                decode.join("ocelli_wasm.js"),
                b"// synthetic decode glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                decode.join("ocelli_wasm_bg.wasm"),
                b"synthetic decode binary fixture",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                checks.join("ocelli_wasm.js"),
                b"// synthetic checks glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                checks.join("ocelli_wasm_bg.wasm"),
                b"synthetic checks binary fixture",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                waveform.join("ocelli_wasm.js"),
                b"// synthetic waveform glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                waveform.join("ocelli_wasm_bg.wasm"),
                b"synthetic waveform binary fixture",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                volume.join("ocelli_wasm.js"),
                b"// synthetic volume glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                volume.join("ocelli_wasm_bg.wasm"),
                b"synthetic volume binary fixture",
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(root)
    }

    /// A root that also holds the trap-probe out-dirs, so the armed
    /// routes and remap read real files. Plain non-DICOM fixture bytes only.
    fn f202_trap_arming_root(name: &str, built: bool) -> Result<std::path::PathBuf, String> {
        let root = f202_worker_asset_root(name, true)?;
        if built {
            let decode = root.join("crates/ocelli-wasm/target/decode-trap-probe");
            let render = root.join("crates/ocelli-wasm/target/render-trap-probe");
            let volume = root.join("crates/ocelli-wasm/target/volume-trap-probe");
            std::fs::create_dir_all(&decode).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&render).map_err(|error| error.to_string())?;
            std::fs::create_dir_all(&volume).map_err(|error| error.to_string())?;
            std::fs::write(
                decode.join("ocelli_wasm.js"),
                b"// synthetic decode trap glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                decode.join("ocelli_wasm_bg.wasm"),
                b"synthetic decode trap binary fixture",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                render.join("ocelli_wasm.js"),
                b"// synthetic render trap glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                render.join("ocelli_wasm_bg.wasm"),
                b"synthetic render trap binary fixture",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                volume.join("ocelli_wasm.js"),
                b"// synthetic volume trap glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                volume.join("ocelli_wasm_bg.wasm"),
                b"synthetic volume trap binary fixture",
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(root)
    }

    #[test]
    fn f202_trap_arming_arms_only_on_the_exact_value_one() -> Result<(), String> {
        // The arming toggle fails closed: only the exact value `1` arms.
        // `0`, the empty string and unset all stay unarmed, because an
        // operator who writes OCELLI_TEST_ARMING=0 to be explicit must get
        // a server that serves nothing test-only. The values are passed
        // in, so the case never reads the process environment.
        if !arming_from_env(Some(std::ffi::OsStr::new("1"))) {
            return Err("the exact value 1 did not arm".to_owned());
        }
        for value in ["0", ""] {
            if arming_from_env(Some(std::ffi::OsStr::new(value))) {
                return Err(format!("the value {value:?} armed"));
            }
        }
        if arming_from_env(None) {
            return Err("an unset arming setting armed".to_owned());
        }
        Ok(())
    }

    #[test]
    fn f202_trap_arming_unarmed_trap_routes_answer_test_arming() -> Result<(), String> {
        // Without the arming setting nothing test-only is served: the trap
        // routes, the decode and render pair and the volume pair, answer
        // 404 with `X-Ocelli-Error: test-arming`, and the page is the
        // literal. The unarmed state is passed in rather than read through
        // `test_arming`, so the case cannot go red because the shell that
        // ran cargo test exports the setting. The unarmed answer is decided
        // before any filesystem read, so the root here is never touched.
        // The volume pair's row is review pass 3 S1: the arming shape is
        // F-202's exactly, and nothing in an unarmed build can arm it, so
        // the fail-closed answer is what watches the volume routes for the
        // wasm binary too.
        let root = std::path::Path::new("unused-unarmed-root");
        for path in [
            "/lib/decode-trap-probe/ocelli_wasm.js",
            "/lib/decode-trap-probe/ocelli_wasm_bg.wasm",
            "/lib/render-trap-probe/ocelli_wasm.js",
            "/lib/render-trap-probe/ocelli_wasm_bg.wasm",
            "/lib/volume-trap-probe/ocelli_wasm.js",
            "/lib/volume-trap-probe/ocelli_wasm_bg.wasm",
        ] {
            let reply = trap_probe_reply(root, path, false);
            if reply.status != 404 || reply.error != Some("test-arming") {
                return Err(format!(
                    "{path} answered {} {:?}",
                    reply.status, reply.error
                ));
            }
        }
        if served_page_source_arming(HtmlPage::Image, false) != PAGE {
            return Err("the unarmed page is not the page literal".to_owned());
        }
        Ok(())
    }

    #[test]
    fn f202_trap_arming_armed_trap_routes_serve_the_probe_builds() -> Result<(), String> {
        // Armed, the two trap routes serve the panic-probe builds by their
        // literal paths with the glue and binary content types, and a
        // missing build answers the wasm error naming its build command.
        let root = f202_trap_arming_root("trap-routes", true)?;
        let checked = (|| {
            for (path, bytes, mime) in [
                (
                    "/lib/decode-trap-probe/ocelli_wasm.js",
                    b"// synthetic decode trap glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/decode-trap-probe/ocelli_wasm_bg.wasm",
                    b"synthetic decode trap binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/render-trap-probe/ocelli_wasm.js",
                    b"// synthetic render trap glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/render-trap-probe/ocelli_wasm_bg.wasm",
                    b"synthetic render trap binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/volume-trap-probe/ocelli_wasm.js",
                    b"// synthetic volume trap glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/volume-trap-probe/ocelli_wasm_bg.wasm",
                    b"synthetic volume trap binary fixture".as_slice(),
                    "application/wasm",
                ),
            ] {
                let reply = trap_probe_reply(&root, path, true);
                if reply.status != 200
                    || reply.content_type != mime
                    || reply.body != bytes
                    || reply.error.is_some()
                {
                    return Err(format!("{path} answered {}", reply.status));
                }
            }
            let other = trap_probe_reply(&root, "/lib/decode-trap-probe/other.js", true);
            if other.status != 404 || other.error.is_some() {
                return Err(format!("an unlisted trap path answered {}", other.status));
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked?;
        let root = f202_trap_arming_root("trap-routes-missing", false)?;
        let checked = (|| {
            for (path, command) in [
                (
                    "/lib/decode-trap-probe/ocelli_wasm_bg.wasm",
                    "--out-dir target/decode-trap-probe",
                ),
                (
                    "/lib/render-trap-probe/ocelli_wasm_bg.wasm",
                    "--out-dir target/render-trap-probe",
                ),
                (
                    "/lib/volume-trap-probe/ocelli_wasm_bg.wasm",
                    "--out-dir target/volume-trap-probe",
                ),
            ] {
                let reply = trap_probe_reply(&root, path, true);
                if reply.status != 404 || reply.error != Some("wasm") {
                    return Err(format!("{path} answered {}", reply.status));
                }
                if !String::from_utf8_lossy(&reply.body).contains(command) {
                    return Err(format!("{path} did not name {command}"));
                }
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn f202_trap_arming_armed_module_routes_serve_the_trap_builds() -> Result<(), String> {
        // Armed, the three module routes the workers already import serve
        // the trap-probe builds, so a worker's own instance is the probe
        // build. Unarmed, the same routes serve the pkg builds, byte for
        // byte.
        let root = f202_trap_arming_root("trap-remap", true)?;
        let checked = (|| {
            for (path, bytes, mime) in [
                (
                    "/lib/ocelli-wasm-decode/ocelli_wasm.js",
                    b"// synthetic decode trap glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm",
                    b"synthetic decode trap binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/ocelli-wasm/ocelli_wasm.js",
                    b"// synthetic render trap glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-wasm/ocelli_wasm_bg.wasm",
                    b"synthetic render trap binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/ocelli-volume/ocelli_wasm.js",
                    b"// synthetic volume trap glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-volume/ocelli_wasm_bg.wasm",
                    b"synthetic volume trap binary fixture".as_slice(),
                    "application/wasm",
                ),
            ] {
                let reply = library_reply(&root, path, true);
                if reply.status != 200
                    || reply.content_type != mime
                    || reply.bytes() != bytes
                    || reply.error.is_some()
                {
                    if reply.status == 200 && reply.content_type == mime && reply.bytes() != bytes {
                        return Err(format!("armed {path} served the unarmed build"));
                    }
                    return Err(format!("armed {path} answered {}", reply.status));
                }
                let plain = library_reply(&root, path, false);
                if plain.status != 200 || plain.error.is_some() {
                    return Err(format!("unarmed {path} answered {}", plain.status));
                }
                if plain.bytes() == bytes {
                    return Err(format!("unarmed {path} served the trap build"));
                }
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn f202_trap_arming_the_armed_page_carries_the_bootstrap_and_its_policy() -> Result<(), String>
    {
        // Armed, the served viewer page carries the one-line bootstrap ahead
        // of the page's own scripts, and the policy computed over the armed
        // text differs from the page literal's, because its inline hashes
        // cover the bootstrap. The unarmed policy is unchanged.
        let armed = served_page_source_arming(HtmlPage::Image, true);
        if armed == PAGE {
            return Err("the armed page is the unarmed page literal".to_owned());
        }
        let bootstrap = "<script>window.__ocelliTestArming=true;</script>\n";
        let head = match armed.find("<head>\n") {
            Some(at) => at,
            None => return Err("the armed page has no head element".to_owned()),
        };
        if !armed[head + "<head>\n".len()..].starts_with(bootstrap) {
            return Err("the bootstrap is not the first line after head".to_owned());
        }
        if armed.len() != PAGE.len() + bootstrap.len() {
            return Err("the armed page is not the page literal plus one line".to_owned());
        }
        let armed_policy = crate::csp::configured_main_policy(armed, &[], true);
        let plain_policy = crate::csp::document_page_policy(PAGE);
        if armed_policy == plain_policy {
            return Err("the armed policy does not cover the bootstrap".to_owned());
        }
        Ok(())
    }

    #[test]
    fn f202_worker_asset_worker_routes_serve_the_checked_in_source_bytes() -> Result<(), String> {
        // The two fixed worker routes serve the checked-in scripts through
        // their include_str! constants, so the served bytes are the tracked
        // files themselves.
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });
        for (path, source) in [
            ("/render-worker.js", RENDER_WORKER),
            ("/decode-worker.js", DECODE_WORKER),
        ] {
            let reply = get_reply(&viewer, &f202_worker_get_request(path));
            if reply.status != 200
                || reply.content_type != "text/javascript; charset=utf-8"
                || reply.body != source.as_bytes()
            {
                return Err(format!("{path} answered {}", reply.status));
            }
        }
        Ok(())
    }

    #[test]
    fn f202_worker_asset_normal_build_assets_serve_their_fixed_pairs() -> Result<(), String> {
        // Each pair has a fixed directory, literal paths, and distinct MIME types.
        let root = f202_worker_asset_root("built", true)?;
        let checked = (|| {
            for (path, bytes, mime) in [
                (
                    "/lib/ocelli-wasm/ocelli_wasm.js",
                    b"// synthetic render glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-wasm/ocelli_wasm_bg.wasm",
                    b"synthetic render binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/ocelli-wasm-decode/ocelli_wasm.js",
                    b"// synthetic decode glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm",
                    b"synthetic decode binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/ocelli-wasm-checks/ocelli_wasm.js",
                    b"// synthetic checks glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-wasm-checks/ocelli_wasm_bg.wasm",
                    b"synthetic checks binary fixture".as_slice(),
                    "application/wasm",
                ),
                (
                    "/lib/ocelli-wasm-waveform/ocelli_wasm.js",
                    b"// synthetic waveform glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm",
                    b"synthetic waveform binary fixture".as_slice(),
                    "application/wasm",
                ),
            ] {
                let reply = library_reply(&root, path, false);
                if reply.status != 200
                    || reply.content_type != mime
                    || reply.bytes() != bytes
                    || reply.error.is_some()
                {
                    return Err(format!("{path} answered {}", reply.status));
                }
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn f202_worker_asset_missing_build_answers_wasm_and_keeps_the_old_codes() -> Result<(), String>
    {
        // A missing module build is 404 with `X-Ocelli-Error: wasm` and a
        // message naming its actual build prerequisite. The existing library
        // and video missing codes are unchanged by the new match arms.
        let root = f202_worker_asset_root("missing", false)?;
        let checked = (|| {
            for (path, command) in [
                ("/lib/ocelli-wasm/ocelli_wasm.js", "bin/ocelli.sh wasm"),
                ("/lib/ocelli-wasm/ocelli_wasm_bg.wasm", "bin/ocelli.sh wasm"),
                (
                    "/lib/ocelli-wasm-decode/ocelli_wasm.js",
                    "bin/ocelli.sh wasm-decode",
                ),
                (
                    "/lib/ocelli-wasm-decode/ocelli_wasm_bg.wasm",
                    "bin/ocelli.sh wasm-decode",
                ),
                (
                    "/lib/ocelli-wasm-checks/ocelli_wasm.js",
                    "bin/ocelli.sh wasm-checks",
                ),
                (
                    "/lib/ocelli-wasm-checks/ocelli_wasm_bg.wasm",
                    "bin/ocelli.sh wasm-checks",
                ),
                (
                    "/lib/ocelli-wasm-waveform/ocelli_wasm.js",
                    "bin/ocelli.sh wasm-waveform",
                ),
                (
                    "/lib/ocelli-wasm-waveform/ocelli_wasm_bg.wasm",
                    "bin/ocelli.sh wasm-waveform",
                ),
            ] {
                let reply = library_reply(&root, path, false);
                if reply.status != 404 || reply.error != Some("wasm") {
                    return Err(format!("{path} answered {}", reply.status));
                }
                if !String::from_utf8_lossy(&reply.body).contains(command) {
                    return Err(format!("{path} did not name {command}"));
                }
            }
            // The old codes where the match tuple changed beside them.
            let listed = LIBRARY_FILES
                .iter()
                .find(|name| **name != "index")
                .ok_or_else(|| "the list has one name".to_owned())?;
            let library = library_reply(&root, &format!("/lib/ocelli-core/{listed}.js"), false);
            if library.status != 404 || library.error != Some("library") {
                return Err(format!("a missing module answered {}", library.status));
            }
            let video = library_reply(&root, "/lib/ocelli-video/ocelli_wasm.js", false);
            if video.status != 404 || video.error != Some("library") {
                return Err(format!("a missing video build answered {}", video.status));
            }
            let unlisted = library_reply(&root, "/lib/other.js", false);
            if unlisted.status != 404 || unlisted.error.is_some() {
                return Err(format!("an unlisted path answered {}", unlisted.status));
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked
    }

    /// The volume build asset root, F-203 slice D: one `pkg-volume` directory
    /// beside the two the F-202 helper plants, built or missing as asked.
    fn f203_volume_worker_asset_root(
        name: &str,
        built: bool,
    ) -> Result<std::path::PathBuf, String> {
        let root = std::env::temp_dir().join(format!(
            "ocelli-f203-volume-assets-{name}-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).map_err(|error| error.to_string())?;
        if built {
            let volume = root.join("crates/ocelli-wasm/pkg-volume");
            std::fs::create_dir_all(&volume).map_err(|error| error.to_string())?;
            std::fs::write(
                volume.join("ocelli_wasm.js"),
                b"// synthetic volume glue fixture\n",
            )
            .map_err(|error| error.to_string())?;
            std::fs::write(
                volume.join("ocelli_wasm_bg.wasm"),
                b"synthetic volume binary fixture",
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(root)
    }

    #[test]
    fn f203_volume_worker_route_serves_the_checked_in_source_bytes() -> Result<(), String> {
        // The volume worker's fixed route serves the checked-in script
        // through its include_str! constant, with the worker policy
        // attached, exactly as the two F-202 worker routes answer.
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });
        let reply = get_reply(&viewer, &f202_worker_get_request("/volume-worker.js"));
        if reply.status != 200
            || reply.content_type != "text/javascript; charset=utf-8"
            || reply.body != VOLUME_WORKER.as_bytes()
            || !reply.worker_policy
        {
            return Err(format!("/volume-worker.js answered {}", reply.status));
        }
        Ok(())
    }

    #[test]
    fn f203_volume_worker_built_assets_serve_their_fixed_pair() -> Result<(), String> {
        // The two fixed volume build assets are read from the pkg-volume
        // directory by their literal paths, with the glue and binary
        // content types, the decode pair's own shape.
        let root = f203_volume_worker_asset_root("built", true)?;
        let checked = (|| {
            for (path, bytes, mime) in [
                (
                    "/lib/ocelli-volume/ocelli_wasm.js",
                    b"// synthetic volume glue fixture\n".as_slice(),
                    "text/javascript; charset=utf-8",
                ),
                (
                    "/lib/ocelli-volume/ocelli_wasm_bg.wasm",
                    b"synthetic volume binary fixture".as_slice(),
                    "application/wasm",
                ),
            ] {
                let reply = library_reply(&root, path, false);
                if reply.status != 200
                    || reply.content_type != mime
                    || reply.bytes() != bytes
                    || reply.error.is_some()
                {
                    return Err(format!("{path} answered {}", reply.status));
                }
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn f203_volume_worker_missing_build_names_its_wasm_volume_command() -> Result<(), String> {
        // A missing volume module build is 404 with `X-Ocelli-Error: wasm`
        // and a message naming its actual build prerequisite, the way the
        // render and decode missing builds answer.
        let root = f203_volume_worker_asset_root("missing", false)?;
        let checked = (|| {
            for path in [
                "/lib/ocelli-volume/ocelli_wasm.js",
                "/lib/ocelli-volume/ocelli_wasm_bg.wasm",
            ] {
                let reply = library_reply(&root, path, false);
                if reply.status != 404 || reply.error != Some("wasm") {
                    return Err(format!("{path} answered {}", reply.status));
                }
                if !String::from_utf8_lossy(&reply.body).contains("bin/ocelli.sh wasm-volume") {
                    return Err(format!("{path} did not name bin/ocelli.sh wasm-volume"));
                }
            }
            Ok(())
        })();
        std::fs::remove_dir_all(root).map_err(|error| error.to_string())?;
        checked
    }

    #[test]
    fn native_c4_kept_inspection_preserves_the_video_family_marker_per_frame() -> Result<(), String>
    {
        // Deliberately incompatible ordinary pixel declarations under a video
        // syntax prove that this is a family fact, not a decoder-validity claim.
        let native = crate::preview::tests::per_frame_file_as(3, "2.25.241004");
        let mut object = ocelli_dicom::parse_part10(&native)
            .map_err(|e| e.to_string())?
            .into_object();
        object.update_meta(|meta| {
            meta.transfer_syntax = "1.2.840.10008.1.2.4.102".into();
            meta.media_storage_sop_class_uid = "1.2.840.10008.5.1.4.1.1.7".into();
            meta.media_storage_sop_instance_uid = "2.25.241004".into();
        });
        object.remove_element(dicom_core::Tag(0x7fe0, 0x0010));
        let mut bytes = Vec::new();
        object.write_all(&mut bytes).map_err(|e| e.to_string())?;
        let (reply, kept) = inspect_post(&bytes, 0, KEPT_INSPECT_CAP);
        let first = reply.map_err(|e| e.to_string())?;
        assert!(first.contains("\"videoTransferSyntax\":true"));
        let kept = kept.ok_or("per-frame inspect replies absent")?;
        for frame in 0..3 {
            let expected = inspect_json(&bytes, frame).map_err(|e| e.to_string())?;
            let actual = kept.reply(frame).ok_or("kept frame absent")?;
            assert_eq!(actual, expected);
            assert!(actual.contains("\"videoTransferSyntax\":true"));
        }
        Ok(())
    }

    /// The runtime relative imports of one module: `import` and `export`
    /// statements naming `./<name>.js`, without `import type` and `export
    /// type`, which emit nothing the browser loads.
    fn runtime_imports(source: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut statement = String::new();
        for line in source.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("import") || trimmed.starts_with("export") {
                statement = trimmed.to_owned();
            } else if !statement.is_empty() {
                statement.push(' ');
                statement.push_str(trimmed);
            }
            if statement.is_empty() || !trimmed.ends_with(';') {
                continue;
            }
            let typed =
                statement.starts_with("import type") || statement.starts_with("export type");
            if !typed {
                if let Some((_, rest)) = statement.split_once("\"./")
                    && let Some((name, _)) = rest.split_once(".js\"")
                {
                    found.push(name.to_owned());
                } else if let Some((_, rest)) = statement.split_once("'./")
                    && let Some((name, _)) = rest.split_once(".js'")
                {
                    found.push(name.to_owned());
                }
            }
            statement.clear();
        }
        found
    }

    #[test]
    fn library_files_match_the_runtime_roots_closure() -> Result<(), String> {
        // AC16. The allowlist is the relative runtime import closure of
        // `index.ts`, `video.worker.ts` and `video-folder-page.ts`, read from
        // tracked sources, so a
        // module added to the package without a name here is caught here.
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/core/src");
        let mut seen: Vec<String> = Vec::new();
        // new URL("./video.worker.js", import.meta.url) is a worker entry,
        // not a static import edge from index. The page's private client is
        // dynamically imported from HTML. All three are explicit roots.
        let mut pending = vec![
            "index".to_owned(),
            "video.worker".to_owned(),
            "video-folder-page".to_owned(),
        ];
        while let Some(name) = pending.pop() {
            if seen.contains(&name) {
                continue;
            }
            let text = std::fs::read_to_string(src.join(format!("{name}.ts")))
                .map_err(|error| format!("{name}.ts: {error}"))?;
            pending.extend(runtime_imports(&text));
            seen.push(name);
        }
        seen.sort();
        let mut listed: Vec<String> = LIBRARY_FILES
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        listed.sort();
        if listed != seen {
            return Err(format!(
                "LIBRARY_FILES is {listed:?}, the closure is {seen:?}"
            ));
        }
        if seen.iter().any(|name| name.ends_with(".test")) {
            return Err("the closure reached a test module".to_owned());
        }
        // The parser sees a type-only edge and a multi-line statement.
        let sample = "export type { A } from \"./kinds.js\";\nexport {\n  b,\n} from \"./bulk.js\";\nimport type { C } from \"./types.js\";\n";
        if runtime_imports(sample) != ["bulk"] {
            return Err(format!(
                "the import reader read {:?}",
                runtime_imports(sample)
            ));
        }
        Ok(())
    }

    #[test]
    fn a_request_body_is_held_at_its_declared_length() -> Result<(), &'static str> {
        // 100003 is not a power of two. Doubling the read buffer would keep
        // 131072 bytes, and that spare capacity would stay in a held file.
        let declared = 100_003_usize;
        let mut stream = std::io::Cursor::new(vec![9_u8; declared]);
        let mut pending = Vec::new();
        let body = fill_body(&mut stream, &mut pending, 0, declared, exact_body)
            .map_err(|_| "the declared body could not be read")?;
        if body.len() != declared {
            return Err("the request body length was not the declared length");
        }
        if body.capacity() != declared {
            return Err("the request body kept spare capacity");
        }
        if pending.capacity() > HEADER_CAP {
            return Err("the connection buffer kept the body");
        }
        Ok(())
    }

    #[test]
    fn a_body_is_inflight_while_read_and_not_twice_once_cached() -> Result<(), String> {
        // Slice 0 is one 96 by 128 16-bit frame. 96 * 128 * 2 = 24576 sample bytes.
        let file = slice(0).ok_or_else(|| "synthetic slice 0 was absent".to_owned())?;
        let declared = file.len();
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });
        let during_inflight = std::sync::atomic::AtomicUsize::new(usize::MAX);
        let during_files = std::sync::atomic::AtomicUsize::new(usize::MAX);
        let during_used = std::sync::atomic::AtomicUsize::new(usize::MAX);
        let mut stream = WatchRead {
            inner: std::io::Cursor::new(file),
            on_first: Some(|| {
                let census = viewer.memory_census();
                during_inflight.store(census.inflight, std::sync::atomic::Ordering::Relaxed);
                during_files.store(census.files, std::sync::atomic::Ordering::Relaxed);
                during_used.store(census.pressure.used, std::sync::atomic::Ordering::Relaxed);
            }),
        };
        let mut pending = Vec::new();
        let body = fill_body(&mut stream, &mut pending, 0, declared, |need| {
            begin_body(&viewer, need)
        })
        .map_err(|_| "the declared body could not be read".to_owned())?;
        let capacity = body.capacity();
        if capacity != declared {
            return Err(format!(
                "the body capacity was {capacity} for {declared} declared bytes"
            ));
        }
        let seen_inflight = during_inflight.load(std::sync::atomic::Ordering::Relaxed);
        let seen_files = during_files.load(std::sync::atomic::Ordering::Relaxed);
        let seen_used = during_used.load(std::sync::atomic::Ordering::Relaxed);
        if seen_inflight != capacity || seen_files != 0 || seen_used != 0 {
            return Err(format!(
                "during the read inflight was {seen_inflight}, files {seen_files}, used {seen_used}"
            ));
        }
        let filled = viewer.memory_census();
        if filled.inflight != capacity || filled.files != 0 || filled.frames != 0 {
            return Err(format!(
                "after the read inflight was {}, files {}, frames {}",
                filled.inflight, filled.files, filled.frames
            ));
        }
        let mut charge = BodyCharge {
            viewer: &viewer,
            bytes: capacity,
            counted: false,
            slot: None,
        };
        let reply = file_route(
            &viewer,
            Request {
                method: "POST".to_owned(),
                path: "/file".to_owned(),
                body,
                frame: FrameRequest::default(),
                file_id: None,
                display: DisplayHeaders::default(),
                page: None,
                compare_hold: None,
                points: PointsHeader::Absent,
                shape: None,
                region: None,
                dicweb: None,
                slide_media: None,
                video_reply: None,
                close: true,
                body_charge: capacity,
                body_counted: false,
                body_slot: None,
            },
            &mut charge,
        );
        if reply.status != 200 || reply.held_flag != Some(1) {
            return Err(format!("the file was not cached: status {}", reply.status));
        }
        if charge.bytes != 0 {
            return Err("the cached file stayed inflight".to_owned());
        }
        let id_text = reply
            .file_id
            .clone()
            .ok_or_else(|| "the file id was missing".to_owned())?;
        let id = FileId::parse(&id_text).ok_or_else(|| "the file id did not parse".to_owned())?;
        let cached = viewer.memory_census();
        if cached.inflight != 0 || cached.files != 1 || cached.pressure.used < capacity {
            return Err(format!(
                "after cache inflight was {}, files {}, used {}",
                cached.inflight, cached.files, cached.pressure.used
            ));
        }
        let (preview, _permit) = preview_held(
            &viewer,
            id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if preview.status != 200 {
            return Err(format!("the preview status was {}", preview.status));
        }
        let done = viewer.memory_census();
        if done.inflight != 0 || done.files != 0 || done.frames != 1 {
            return Err(format!(
                "after the frame inflight was {}, files {}, frames {}",
                done.inflight, done.files, done.frames
            ));
        }
        let steps = viewer.inflight_steps();
        let reading = step_named(&steps, "reading")?;
        let cached_step = step_named(&steps, "cached")?;
        let decoding = step_named(&steps, "decoding")?;
        let frame = step_named(&steps, "frame")?;
        if reading.inflight != capacity || reading.files != 0 || reading.used != 0 {
            return Err(format!(
                "the reading step was inflight {} files {} used {}",
                reading.inflight, reading.files, reading.used
            ));
        }
        if cached_step.inflight != 0 || cached_step.files != 1 || cached_step.used < capacity {
            return Err(format!(
                "the cached step was inflight {} files {} used {}",
                cached_step.inflight, cached_step.files, cached_step.used
            ));
        }
        let sample_floor = 96_usize * 128 * 2;
        if decoding.files != 1
            || decoding.frames != 0
            || decoding.inflight < sample_floor
            || decoding.inflight >= capacity
            || decoding.used < capacity
        {
            return Err(format!(
                "the decoding step was inflight {} files {} frames {} used {}",
                decoding.inflight, decoding.files, decoding.frames, decoding.used
            ));
        }
        // Not twice means the frame step holds the decoded frame's own charge
        // and nothing else, so neither the body nor the encoded file is still
        // counted beside it. F-247 grew `HeldFrame` by three inline fields,
        // the mask result, the shutter absent value and the overlay bits, so
        // the frame's charge no longer sits below this fixture's file length
        // and the older comparison with the cached file stopped holding. The
        // floor is independent of `charged_bytes`: the 96 by 128 samples at
        // two bytes each and the struct itself, so a frame that under-charges
        // its own pixels is red as well.
        let PreviewSource::Hit(held) = viewer.preview_source(id, 0) else {
            return Err("the decoded frame was not held".to_owned());
        };
        let frame_charge = held.charged_bytes();
        let frame_floor = sample_floor + std::mem::size_of::<crate::preview::HeldFrame>();
        if frame.inflight != 0
            || frame.files != 0
            || frame.frames != 1
            || frame.used != frame_charge
            || frame.used < frame_floor
        {
            return Err(format!(
                "the frame step was inflight {} files {} frames {} used {}, frame charge {}, cached used {}",
                frame.inflight,
                frame.files,
                frame.frames,
                frame.used,
                frame_charge,
                cached_step.used
            ));
        }
        Ok(())
    }

    fn step_named<'a>(
        steps: &'a [crate::held::InflightStep],
        label: &str,
    ) -> Result<&'a crate::held::InflightStep, String> {
        steps
            .iter()
            .find(|step| step.label == label)
            .ok_or_else(|| format!("the {label} step was missing"))
    }

    struct WatchRead<R, F> {
        inner: R,
        on_first: Option<F>,
    }

    impl<R: std::io::Read, F: FnOnce()> std::io::Read for WatchRead<R, F> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if let Some(hook) = self.on_first.take() {
                hook();
            }
            self.inner.read(buf)
        }
    }

    #[test]
    fn a_second_preview_does_not_keep_a_second_byte_buffer() -> Result<(), String> {
        let bytes = slice(0).ok_or("synthetic slice 0 was absent")?;
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        });
        let id = viewer
            .insert_file(bytes)
            .ok_or("the synthetic slice was not held")?;
        let (first, _permit) = preview_held(
            &viewer,
            id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if first.status != 200 {
            return Err(format!("the first preview status was {}", first.status));
        }
        let pixels = first.body.len();
        let pixel_bytes = pixels
            .checked_mul(2)
            .ok_or("pixel byte length overflowed")?;
        // Little-endian words are borrowed. A copy would keep a second frame.
        let expected_native = if cfg!(target_endian = "little") {
            0
        } else {
            pixel_bytes
        };
        viewer.recycle_grey(first.body);
        let (native, grey) = viewer.byte_buffer_capacities();
        if native != expected_native {
            return Err(format!(
                "the native buffer capacity was {native} for {pixel_bytes} pixel bytes"
            ));
        }
        if grey != pixels {
            return Err(format!(
                "the grey buffer capacity was {grey} for {pixels} pixels"
            ));
        }
        let (second, _permit) = preview_held(
            &viewer,
            id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if second.status != 200 {
            return Err(format!("the second preview status was {}", second.status));
        }
        if second.body.len() != pixels {
            return Err(format!(
                "the second preview length was {} for {pixels} pixels",
                second.body.len()
            ));
        }
        viewer.recycle_grey(second.body);
        let (native_again, grey_again) = viewer.byte_buffer_capacities();
        if native_again != expected_native {
            return Err(format!(
                "the second preview left native capacity {native_again}"
            ));
        }
        if grey_again != pixels {
            return Err(format!(
                "the second preview left grey capacity {grey_again}"
            ));
        }
        Ok(())
    }

    #[test]
    fn concurrent_previews_and_headers_keep_the_posted_file() -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::with_connection_cap(
            ViewerConfig {
                cache_bytes: 8 * 1024 * 1024,
            },
            8,
        ));
        let serving = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, serving);
        });
        let bytes = slice(0).ok_or("synthetic slice 0 was absent")?;
        let posted = post_bytes(addr, &bytes)?;
        if !status_is(&posted, 200) {
            return Err(format!("the only post was not accepted: {posted}"));
        }
        let id = header_value(&posted, "X-Ocelli-File").ok_or("the file id was missing")?;
        let parsed = FileId::parse(&id).ok_or("the file id did not parse")?;
        let first_permit = viewer
            .loan_workspace(&mut || true)
            .ok_or("the first permit was missing")?;
        let second_permit = viewer
            .loan_workspace(&mut || true)
            .ok_or("the second permit was missing")?;
        let before = viewer.preview_calls();
        let first_addr = addr;
        let first_id = id.clone();
        let first = std::thread::spawn(move || request_preview(first_addr, &first_id));
        wait_for_preview(&viewer, before)?;
        if viewer.file_bytes(parsed).is_none() {
            return Err("the held file was removed while a decode waited".to_owned());
        }
        let headers = request_headers(addr, &id)?;
        if !status_is(&headers, 200) {
            return Err(format!("headers during a decode were not 200: {headers}"));
        }
        let mid = viewer.preview_calls();
        let second_addr = addr;
        let second_id = id.clone();
        let second = std::thread::spawn(move || request_preview(second_addr, &second_id));
        wait_for_preview(&viewer, mid)?;
        if viewer.file_bytes(parsed).is_none() {
            return Err("the held file was removed for a second preview".to_owned());
        }
        drop(first_permit);
        drop(second_permit);
        let first_reply = first
            .join()
            .map_err(|_| "the first preview thread panicked".to_owned())??;
        let second_reply = second
            .join()
            .map_err(|_| "the second preview thread panicked".to_owned())??;
        if !status_is(&first_reply, 200) || !status_is(&second_reply, 200) {
            return Err(format!(
                "concurrent previews were not both 200\n{first_reply}\n{second_reply}"
            ));
        }
        Ok(())
    }

    fn request_forget(addr: std::net::SocketAddr, body: &str) -> Result<String, String> {
        let request = format!(
            "POST /forget HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        read_http(addr, request.as_bytes())
    }

    /// F-226 AC12 on the process server, where a preview decodes on a
    /// decode worker. Both decode permits are held, so a preview that has
    /// taken the posted bytes waits for one. The id is forgotten over HTTP
    /// while it waits. Once the permits are free the preview is still served,
    /// and nothing of the id is held afterwards.
    #[test]
    fn a_forget_during_a_pooled_decode_is_not_undone_by_its_store() -> Result<(), String> {
        let (addr, viewer) = grey_server(8)?;
        let bytes = slice(0).ok_or("synthetic slice 0 was absent")?;
        let posted = bytes.len();
        let id = post_id(addr, &bytes)?;
        let first = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the first decode permit was missing")?;
        let second = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the second decode permit was missing")?;
        let before = viewer.preview_calls();
        let preview_id = id.clone();
        let preview = std::thread::spawn(move || request_preview(addr, &preview_id));
        wait_for_preview(&viewer, before)?;
        let forgot = request_forget(addr, &id)?;
        let expected = format!("{{\"files\":1,\"frames\":0,\"bytes\":{posted},\"unknown\":0}}");
        if !status_is(&forgot, 200) || !forgot.ends_with(&expected) {
            return Err(format!("the forget during the decode answered {forgot}"));
        }
        drop(first);
        drop(second);
        let reply = preview
            .join()
            .map_err(|_| "the preview thread panicked".to_owned())??;
        expect_status(&reply, 200, "the preview whose id was forgotten")?;
        let census = census_until(
            &viewer,
            Duration::from_secs(5),
            "the forgotten id",
            |census| census.inflight == 0,
        )?;
        if census.files != 0 || census.frames != 0 || census.pressure.used != 0 {
            return Err(format!(
                "after the decode the cache held {} files, {} frames, {} bytes",
                census.files, census.frames, census.pressure.used
            ));
        }
        let again = request_preview(addr, &id)?;
        expect_status(&again, 410, "a later preview of the forgotten id")
    }

    /// Nothing of the forgotten id is held once the decode has returned.
    fn nothing_held_after(viewer: &Viewer, what: &str) -> Result<(), String> {
        let census = census_until(viewer, Duration::from_secs(5), what, |census| {
            census.inflight == 0
        })?;
        if census.files != 0 || census.frames != 0 || census.pressure.used != 0 {
            return Err(format!(
                "{what}: after the decode the cache held {} files, {} frames, {} bytes",
                census.files, census.frames, census.pressure.used
            ));
        }
        Ok(())
    }

    /// F-226 review pass 5 S1. `/value` on the process server decodes a held
    /// file that is not yet decoded on a decode worker, through
    /// `decode_for_value`. Both decode permits are held while the id is
    /// forgotten, so the decode's store comes after the forget and must not
    /// undo it. The value is still answered.
    #[test]
    fn a_forget_during_a_value_decode_is_not_undone_by_its_store() -> Result<(), String> {
        let (addr, viewer) = grey_server(8)?;
        let bytes = slice(0).ok_or("synthetic slice 0 was absent")?;
        let id = post_id(addr, &bytes)?;
        let first = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the first decode permit was missing")?;
        let second = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the second decode permit was missing")?;
        let before = viewer.preview_calls();
        let value_id = id.clone();
        let value = std::thread::spawn(move || {
            let request = format!(
                "POST /value HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {value_id}\r\nX-Ocelli-Points: 1,1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            read_http(addr, request.as_bytes())
        });
        wait_for_preview(&viewer, before)?;
        let forgot = request_forget(addr, &id)?;
        expect_status(&forgot, 200, "the forget during the value decode")?;
        drop(first);
        drop(second);
        let reply = value
            .join()
            .map_err(|_| "the value thread panicked".to_owned())??;
        expect_status(&reply, 200, "the value whose id was forgotten")?;
        nothing_held_after(&viewer, "the value decode")
    }

    /// F-226 review pass 5 S1. A viewer with no decode workers previews on
    /// the request thread through `preview_held`. Both permits are held while
    /// the id is forgotten, and the preview is still served.
    #[test]
    fn a_forget_during_a_direct_decode_is_not_undone_by_its_store() -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::with_connection_cap(
            ViewerConfig {
                cache_bytes: 8 * 1024 * 1024,
            },
            8,
        ));
        let serving = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, serving);
        });
        let bytes = slice(0).ok_or("synthetic slice 0 was absent")?;
        let id = post_id(addr, &bytes)?;
        let first = viewer
            .loan_workspace(&mut || true)
            .ok_or("the first permit was missing")?;
        let second = viewer
            .loan_workspace(&mut || true)
            .ok_or("the second permit was missing")?;
        let before = viewer.preview_calls();
        let preview_id = id.clone();
        let preview = std::thread::spawn(move || request_preview(addr, &preview_id));
        wait_for_preview(&viewer, before)?;
        let forgot = request_forget(addr, &id)?;
        expect_status(&forgot, 200, "the forget during the direct decode")?;
        drop(first);
        drop(second);
        let reply = preview
            .join()
            .map_err(|_| "the preview thread panicked".to_owned())??;
        expect_status(&reply, 200, "the direct preview whose id was forgotten")?;
        nothing_held_after(&viewer, "the direct decode")
    }

    /// F-226 review pass 5 D1. The grey cap is full, so a decode whose id is
    /// forgotten meanwhile renders into no room and waits. Its frame is not
    /// stored, so when the wait ends the second round finds the id gone and
    /// answers 410. Afterwards only the stalls' 3000 by 2900 frame is held.
    #[test]
    fn a_forgotten_decode_that_waits_for_grey_answers_gone() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let small_id = post_id(addr, &small)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let first = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the first decode permit was missing")?;
        let second = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the second decode permit was missing")?;
        let before = viewer.preview_calls();
        let started = std::time::Instant::now();
        let waiter = send_late(addr, &id_preview(&small_id, ""))?;
        wait_for_preview(&viewer, before)?;
        let forgot = request_forget(addr, &small_id)?;
        expect_status(&forgot, 200, "the forget before the decode")?;
        drop(first);
        drop(second);
        waiters_reach(&viewer, 1)?;
        drop(stalls);
        let text = read_late(waiter, started, "the forgotten waiting preview")?;
        expect_status(&text, 410, "the forgotten waiting preview")?;
        replies_settle(&viewer, "after the forgotten wait")?;
        let census = viewer.memory_census();
        if census.files != 0 || census.frames != 1 {
            return Err(format!(
                "after the wait the cache held {} files and {} frames, not the stalls' one frame",
                census.files, census.frames
            ));
        }
        let again = request_preview(addr, &small_id)?;
        expect_status(&again, 410, "a later preview of the forgotten id")
    }

    #[test]
    fn a_reply_reading_a_frame_keeps_it_cached_for_the_next_preview() -> Result<(), String> {
        // Slice 0 is 96 by 128 and slice 1 is the same 24576 sample bytes with
        // different rows of pixels. Both are single-frame objects, so the
        // encoded bytes leave when the frame is stored.
        let mut file_a = slice(0).ok_or("synthetic slice 0 was absent")?;
        let mut file_b = slice(1).ok_or("synthetic slice 1 was absent")?;
        file_a.shrink_to_fit();
        file_b.shrink_to_fit();
        let file_b_cap = file_b.capacity();
        let file_b_copy = file_b.clone();
        let probe = Viewer::new(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let probe_id = probe
            .insert_file(file_a.clone())
            .ok_or("the probe file was refused")?;
        let (probe_reply, _) = preview_held(
            &probe,
            probe_id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if probe_reply.status != 200 {
            return Err(format!(
                "the probe preview status was {}",
                probe_reply.status
            ));
        }
        let frame_used = probe.pressure().used;
        if frame_used == 0 {
            return Err("the probe frame cost nothing".to_owned());
        }
        // The budget holds file B's bytes beside frame A, and leaves frame A
        // one byte short of also holding frame B's claim. The claim for B then
        // reaches the steal, finds A's frame being read, and must leave it.
        let budget = frame_used
            .saturating_mul(2)
            .saturating_add(file_b_cap)
            .saturating_sub(1);
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: budget,
        });
        let id_a = viewer.insert_file(file_a).ok_or("file A was refused")?;
        let (first, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if first.status != 200 {
            return Err(format!("preview A status was {}", first.status));
        }
        // A reply is reading frame A: the Arc a render holds while it works.
        let reading = match viewer.preview_source(id_a, 0) {
            PreviewSource::Hit(frame) => frame,
            PreviewSource::Shared(_) | PreviewSource::Gone | PreviewSource::VideoRequired => {
                return Err("frame A was not cached after its preview".to_owned());
            }
        };
        let id_b = viewer.insert_file(file_b).ok_or("file B was refused")?;
        let fresh = preview_frame(&file_b_copy, FrameRequest::default())
            .map_err(|error| format!("a fresh decode of B failed: {error}"))?;
        let (second, _) = preview_held(
            &viewer,
            id_b,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if second.status != 200 {
            return Err(format!("preview B status was {}", second.status));
        }
        if second.body != fresh.grey {
            return Err("preview B differed from a fresh decode".to_owned());
        }
        // The image on screen is still served from the cache. A 410 would
        // make the page re-post the file.
        let (again, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if again.status != 200 {
            return Err(format!(
                "the frame being read answered {}: the page would re-post",
                again.status
            ));
        }
        if again.body != first.body {
            return Err("the frame being read changed its grey".to_owned());
        }
        if again.source != Some("held") {
            return Err("the frame being read was not served from the cache".to_owned());
        }
        drop(reading);
        Ok(())
    }

    /// Slice 1 with a Rescale Type (0028,1054) of `len` letters `A`, placed
    /// before VOI LUT Function (0028,1056) so the elements stay in order.
    fn slice_one_with_rescale_type(len: u16) -> Result<Vec<u8>, String> {
        slice_one_with(&"A".repeat(usize::from(len)), 0)
    }

    /// One explicit VR little endian element with a short length.
    fn short_element(tag: (u16, u16), vr: [u8; 2], text: &[u8]) -> Result<Vec<u8>, String> {
        let mut value = text.to_vec();
        if !value.len().is_multiple_of(2) {
            value.push(b' ');
        }
        let length = u16::try_from(value.len()).map_err(|_| "element length")?;
        let mut element = Vec::new();
        element.extend_from_slice(&tag.0.to_le_bytes());
        element.extend_from_slice(&tag.1.to_le_bytes());
        element.extend_from_slice(&vr);
        element.extend_from_slice(&length.to_le_bytes());
        element.extend(value);
        Ok(element)
    }

    /// Put `element` in front of the first element that starts with `marker`.
    fn splice_before(file: &[u8], marker: &[u8], element: &[u8]) -> Result<Vec<u8>, String> {
        let at = file
            .windows(marker.len())
            .position(|window| window == marker)
            .ok_or("the marker element is absent")?;
        let mut out = Vec::with_capacity(file.len() + element.len());
        out.extend_from_slice(file.get(..at).ok_or("split outside the file")?);
        out.extend_from_slice(element);
        out.extend_from_slice(file.get(at..).ok_or("split outside the file")?);
        Ok(out)
    }

    /// Slice 1 with Rescale Type `unit` and `comments` bytes of Image
    /// Comments (0020,4000), each spliced in tag order. A unit outside ASCII
    /// also gets Specific Character Set (0008,0005) ISO_IR 192, UTF-8.
    fn slice_one_with(unit: &str, comments: u16) -> Result<Vec<u8>, String> {
        let mut file = slice(1).ok_or("synthetic slice 1 was absent")?;
        if !unit.is_empty() {
            let element = short_element((0x0028, 0x1054), *b"LO", unit.as_bytes())?;
            file = splice_before(&file, &[0x28, 0x00, 0x56, 0x10, b'C', b'S'], &element)?;
        }
        if comments > 0 {
            let element =
                short_element((0x0020, 0x4000), *b"LT", &vec![b' '; usize::from(comments)])?;
            file = splice_before(&file, &[0x28, 0x00, 0x02, 0x00, b'U', b'S'], &element)?;
        }
        if !unit.is_ascii() {
            let element = short_element((0x0008, 0x0005), *b"CS", b"ISO_IR 192")?;
            file = splice_before(&file, &[0x08, 0x00, 0x16, 0x00, b'U', b'I'], &element)?;
        }
        Ok(file)
    }

    /// Preview one file into `viewer` and require 200.
    fn previewed(viewer: &Viewer, file: Vec<u8>, name: &str) -> Result<FileId, String> {
        let id = viewer
            .insert_file(file)
            .ok_or_else(|| format!("file {name} was refused"))?;
        let (reply, _) = preview_held(
            viewer,
            id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if reply.status != 200 {
            return Err(format!("preview {name} status was {}", reply.status));
        }
        Ok(id)
    }

    /// The charge of slice 0's held frame, whose unit comes from the CT rule.
    fn rule_frame_charge() -> Result<usize, String> {
        let probe = Viewer::new(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let mut file = slice(0).ok_or("synthetic slice 0 was absent")?;
        file.shrink_to_fit();
        previewed(&probe, file, "probe")?;
        Ok(probe.pressure().used)
    }

    #[test]
    fn the_steal_route_makes_room_for_a_long_unit() -> Result<(), String> {
        // Frame X (slice 2, nobody reading) is cached first, then frame A
        // (slice 0), which a reply holds. File B is slice 1 with a 64-letter
        // Rescale Type, legal LO per PS3.5 Table 6.2-1, and 1024 bytes of
        // Image Comments so that A's own claim did not need X's room. Every
        // frame has the same sample length, so B's claim steals X. X and A
        // charge F each, B charges F + 64, and the budget is 2F + file B +
        // 63, one byte short of A, file B and B together. The steal frees
        // only F, so the claim has to make the rest of the room without
        // evicting the frame being read.
        let frame_used = rule_frame_charge()?;
        let mut file_x = slice(2).ok_or("synthetic slice 2 was absent")?;
        let mut file_a = slice(0).ok_or("synthetic slice 0 was absent")?;
        let mut file_b = slice_one_with(&"A".repeat(64), 1024)?;
        file_x.shrink_to_fit();
        file_a.shrink_to_fit();
        file_b.shrink_to_fit();
        let budget = frame_used
            .saturating_mul(2)
            .saturating_add(file_b.capacity())
            .saturating_add(63);
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: budget,
        });
        let id_x = previewed(&viewer, file_x, "X")?;
        let id_a = previewed(&viewer, file_a, "A")?;
        let reading = match viewer.preview_source(id_a, 0) {
            PreviewSource::Hit(frame) => frame,
            PreviewSource::Shared(_) | PreviewSource::Gone | PreviewSource::VideoRequired => {
                return Err("frame A was not cached after its preview".to_owned());
            }
        };
        let (reused_before, fresh_before) = viewer.buffer_claims();
        previewed(&viewer, file_b, "B")?;
        let (reused_after, fresh_after) = viewer.buffer_claims();
        if reused_after != reused_before + 1 || fresh_after != fresh_before {
            return Err(format!(
                "B's claim went from reused {reused_before} fresh {fresh_before} to reused \
                 {reused_after} fresh {fresh_after}, so it did not steal X's buffer"
            ));
        }
        let (again, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if again.status != 200 || again.source != Some("held") {
            return Err(format!(
                "the frame being read answered {} from {:?}",
                again.status, again.source
            ));
        }
        // X's frame left with its buffer, and its bytes had already gone.
        let (stolen, _) = preview_held(
            &viewer,
            id_x,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if stolen.status != 410 {
            return Err(format!(
                "frame X answered {} after its buffer was stolen",
                stolen.status
            ));
        }
        drop(reading);
        Ok(())
    }

    #[test]
    fn the_claim_charges_the_value_facts_struct() -> Result<(), String> {
        // A Rescale Type of 64 copies of U+10000 is 64 characters, legal LO
        // per PS3.5 Table 6.2-1, and 256 bytes in UTF-8 (4 bytes each, RFC
        // 3629), the whole unit bound. B charges F + 256, where F is A's
        // charge from the CT rule. The budget is 2F + 256 + file B - 1. A
        // claim that leaves out the boxed facts is short by their size, fits
        // without making room, and the store then evicts frame A while a
        // reply reads it. The whole claim makes its room first.
        let frame_used = rule_frame_charge()?;
        let mut file_a = slice(0).ok_or("synthetic slice 0 was absent")?;
        let mut file_b = slice_one_with(&"\u{10000}".repeat(64), 0)?;
        file_a.shrink_to_fit();
        file_b.shrink_to_fit();
        let budget = frame_used
            .saturating_mul(2)
            .saturating_add(256)
            .saturating_add(file_b.capacity())
            .saturating_sub(1);
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: budget,
        });
        let id_a = previewed(&viewer, file_a, "A")?;
        let reading = match viewer.preview_source(id_a, 0) {
            PreviewSource::Hit(frame) => frame,
            PreviewSource::Shared(_) | PreviewSource::Gone | PreviewSource::VideoRequired => {
                return Err("frame A was not cached after its preview".to_owned());
            }
        };
        let id_b = previewed(&viewer, file_b, "B")?;
        let used = viewer.pressure().used;
        if used != frame_used.saturating_mul(2).saturating_add(256) {
            return Err(format!(
                "held bytes were {used}, not A and a B with a 256-byte unit"
            ));
        }
        let (again, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if again.status != 200 || again.source != Some("held") {
            return Err(format!(
                "the frame being read answered {} from {:?}",
                again.status, again.source
            ));
        }
        let _ = id_b;
        drop(reading);
        Ok(())
    }

    #[test]
    fn a_long_file_unit_does_not_evict_a_frame_being_read() -> Result<(), String> {
        // PS3.5 Table 6.2-1: LO is 64 chars maximum, so a Rescale Type of 64
        // letters is legal. Frame B owns those 64 bytes of unit text and
        // frame A, from the CT rule, owns none, so B's charge is A's charge
        // plus 64. The budget holds frame A, file B and frame B's charge
        // less one byte. A claim that does not cover the unit fits without
        // a steal, and the store then has to evict frame A while a reply is
        // reading it. A claim that covers the unit reaches the steal first.
        let mut file_a = slice(0).ok_or("synthetic slice 0 was absent")?;
        let mut file_b = slice_one_with_rescale_type(64)?;
        file_a.shrink_to_fit();
        file_b.shrink_to_fit();
        let file_b_cap = file_b.capacity();
        let probe = Viewer::new(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let probe_id = probe
            .insert_file(file_a.clone())
            .ok_or("the probe file was refused")?;
        let (probe_reply, _) = preview_held(
            &probe,
            probe_id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if probe_reply.status != 200 {
            return Err(format!(
                "the probe preview status was {}",
                probe_reply.status
            ));
        }
        let frame_used = probe.pressure().used;
        let budget = frame_used
            .saturating_mul(2)
            .saturating_add(64)
            .saturating_add(file_b_cap)
            .saturating_sub(1);
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: budget,
        });
        let id_a = viewer.insert_file(file_a).ok_or("file A was refused")?;
        let (first, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if first.status != 200 {
            return Err(format!("preview A status was {}", first.status));
        }
        let reading = match viewer.preview_source(id_a, 0) {
            PreviewSource::Hit(frame) => frame,
            PreviewSource::Shared(_) | PreviewSource::Gone | PreviewSource::VideoRequired => {
                return Err("frame A was not cached after its preview".to_owned());
            }
        };
        let id_b = viewer.insert_file(file_b).ok_or("file B was refused")?;
        let (second, _) = preview_held(
            &viewer,
            id_b,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if second.status != 200 {
            return Err(format!("preview B status was {}", second.status));
        }
        let (again, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if again.status != 200 || again.source != Some("held") {
            return Err(format!(
                "the frame being read answered {} from {:?}",
                again.status, again.source
            ));
        }
        drop(reading);
        Ok(())
    }

    #[test]
    fn a_pooled_server_posts_and_previews_on_two_workers() -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::server(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        }));
        let serving = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, serving);
        });
        let bytes = slice(0).ok_or("synthetic slice 0 was absent")?;
        let posted = post_bytes(addr, &bytes)?;
        if !status_is(&posted, 200) {
            return Err(format!("the pooled post was not accepted: {posted}"));
        }
        let id = header_value(&posted, "X-Ocelli-File").ok_or("the file id was missing")?;
        let (threads, peak, now) = viewer.body_schedule();
        if threads != 2 || peak != 1 || now != 0 {
            return Err(format!(
                "bodies were threads {threads} peak {peak} now {now}"
            ));
        }
        let preview = request_preview(addr, &id)?;
        if !status_is(&preview, 200) {
            return Err(format!("the pooled preview was not 200: {preview}"));
        }
        let source = header_value(&preview, "X-Ocelli-Source").unwrap_or_default();
        if source != "decoded" {
            return Err(format!("the pooled preview source was {source}"));
        }
        // The response can close before the queued grey return publishes its
        // workspace count. Drain both worker queues before reading the census.
        let first = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the first decode worker was absent")?;
        let second = viewer
            .acquire_decode(None, &mut || true)
            .ok_or("the second decode worker was absent")?;
        if first.worker() == second.worker() {
            return Err("both census barriers used the same decode queue".to_owned());
        }
        first.call(|| ()).ok_or("the first decode queue closed")?;
        second.call(|| ()).ok_or("the second decode queue closed")?;
        let census = viewer.memory_census();
        if census.inflight != 0 || census.frames != 1 || census.workspace == 0 {
            return Err(format!(
                "after preview inflight {} frames {} workspace {}",
                census.inflight, census.frames, census.workspace
            ));
        }
        Ok(())
    }

    #[test]
    fn an_evicted_frame_buffer_is_reused_for_the_next_decode() -> Result<(), String> {
        let mut file_a = slice(0).ok_or("synthetic slice 0 was absent")?;
        let mut file_b = slice(1).ok_or("synthetic slice 1 was absent")?;
        file_a.shrink_to_fit();
        file_b.shrink_to_fit();
        let probe = Viewer::new(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let probe_id = probe
            .insert_file(file_a.clone())
            .ok_or("the probe file was refused")?;
        let (probe_reply, _) = preview_held(
            &probe,
            probe_id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if probe_reply.status != 200 {
            return Err(format!(
                "the probe preview status was {}",
                probe_reply.status
            ));
        }
        let (_, sample_len) = probe
            .cached_sample(probe_id, 0)
            .ok_or("the probe frame was not cached")?;
        let frame_used = probe.pressure().used;
        if sample_len == 0 || frame_used <= sample_len {
            return Err(format!(
                "frame used {frame_used} sample length {sample_len}"
            ));
        }
        // The budget holds the file or the frame, not both. The spare byte
        // under that sum is enough for the evicted sample buffer.
        let file_cap = file_a.capacity().max(file_b.capacity());
        let budget = file_cap + frame_used - 1;
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: budget,
        });
        let id_a = viewer.insert_file(file_a).ok_or("file A was refused")?;
        let (reply_a, _) = preview_held(
            &viewer,
            id_a,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if reply_a.status != 200 {
            return Err(format!("preview A status was {}", reply_a.status));
        }
        let (reused_before, _) = viewer.buffer_claims();
        let id_b = viewer
            .insert_file(file_b.clone())
            .ok_or("file B was refused")?;
        let parked = viewer
            .free_sample_ptr(sample_len)
            .ok_or("the evicted buffer was not parked")?;
        let fresh = preview_frame(&file_b, FrameRequest::default())
            .map_err(|error| format!("a fresh decode of B failed: {error}"))?;
        let (reply_b, _) = preview_held(
            &viewer,
            id_b,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        if reply_b.status != 200 {
            return Err(format!("preview B status was {}", reply_b.status));
        }
        if reply_b.body != fresh.grey {
            return Err("recycled grey differed from a fresh decode".to_owned());
        }
        let (addr, len) = viewer
            .cached_sample(id_b, 0)
            .ok_or("frame B was not cached")?;
        if addr != parked || len != sample_len {
            return Err(format!(
                "recycled pointer {addr} length {len}, parked {parked}, sample {sample_len}"
            ));
        }
        let (reused, _) = viewer.buffer_claims();
        if reused <= reused_before {
            return Err("the decode allocated instead of taking the free buffer".to_owned());
        }
        let census = viewer.memory_census();
        if census.pressure.used.saturating_add(census.free) > budget {
            return Err(format!(
                "used {} free {} budget {budget}",
                census.pressure.used, census.free
            ));
        }
        Ok(())
    }

    #[test]
    fn recycled_grey_matches_a_fresh_decode_for_every_accepted_corpus_file() -> Result<(), String> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let data = root.join("corpus/data");
        if !data.is_dir() {
            return Ok(());
        }
        let manifest = std::fs::read_to_string(root.join("corpus/manifest.tsv"))
            .map_err(|_| "tracked corpus manifest is unreadable".to_owned())?;
        let mut files = 0_usize;
        let mut accepted = 0_usize;
        let mut reused = 0_usize;
        for (row_index, line) in manifest.lines().skip(1).enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let row = row_index + 2;
            let relative = line
                .split('\t')
                .next()
                .ok_or_else(|| format!("manifest row {row} has no path"))?;
            let mut bytes = std::fs::read(data.join(relative))
                .map_err(|_| format!("corpus file for manifest row {row} is unreadable"))?;
            bytes.shrink_to_fit();
            let first = match preview_frame(&bytes, FrameRequest::default()) {
                Ok(preview) => preview,
                Err(_) => continue,
            };
            let total = first.frames;
            let budget = bytes
                .len()
                .saturating_mul(4)
                .saturating_add(8 * 1024 * 1024);
            let viewer = Viewer::new(ViewerConfig {
                cache_bytes: budget,
            });
            prove_recycled_frame(&viewer, &bytes, 0, &first.grey, row)?;
            files = files.saturating_add(1);
            accepted = accepted.saturating_add(1);
            reused = reused.saturating_add(viewer.buffer_claims().0);
            for index in 1..total {
                let request = FrameRequest {
                    frame: index,
                    ..FrameRequest::default()
                };
                let fresh = match preview_frame(&bytes, request) {
                    Ok(preview) => preview,
                    Err(_) => continue,
                };
                let before = viewer.buffer_claims().0;
                prove_recycled_frame(&viewer, &bytes, index, &fresh.grey, row)?;
                accepted = accepted.saturating_add(1);
                reused = reused.saturating_add(viewer.buffer_claims().0.saturating_sub(before));
            }
        }
        if accepted == 0 {
            return Err("the corpus had no file the viewer accepts".to_owned());
        }
        if reused == 0 {
            return Err("no accepted frame reused a sample buffer".to_owned());
        }
        let out_dir = root.join("target/f216-runs");
        std::fs::create_dir_all(&out_dir).map_err(|error| error.to_string())?;
        std::fs::write(
            out_dir.join("corpus-identity.txt"),
            format!(
                "files {files}\nframes {accepted}\ndifferences 0\nreused {reused}\npoison 0xa5\n"
            ),
        )
        .map_err(|error| error.to_string())?;
        Ok(())
    }

    fn prove_recycled_frame(
        viewer: &Viewer,
        bytes: &[u8],
        index: u32,
        fresh_grey: &[u8],
        row: usize,
    ) -> Result<(), String> {
        let request = FrameRequest {
            frame: index,
            ..FrameRequest::default()
        };
        let id = viewer
            .insert_file(bytes.to_vec())
            .ok_or_else(|| format!("manifest row {row} frame {index} was refused"))?;
        let (first, _) = preview_held(viewer, id, request, &DisplayHeaders::default(), None);
        if first.status != 200 {
            return Err(format!(
                "manifest row {row} frame {index} preview status was {}",
                first.status
            ));
        }
        if let Some(diff) = first_grey_diff(&first.body, fresh_grey) {
            return Err(format!(
                "manifest row {row} frame {index} first grey differed at {diff}"
            ));
        }
        let sample_len = viewer
            .cached_sample(id, index)
            .ok_or_else(|| format!("manifest row {row} frame {index} was not cached"))?
            .1;
        if !viewer.evict_frame_to_free_list(id, index) {
            return Err(format!(
                "manifest row {row} frame {index} could not be evicted"
            ));
        }
        let parked = viewer
            .free_sample_ptr(sample_len)
            .ok_or_else(|| format!("manifest row {row} frame {index} buffer was not parked"))?;
        // The parked buffer still holds this frame's samples, so a decode that
        // skipped a byte would reproduce it by accident. 0xA5 is not that.
        if viewer.poison_free_samples(sample_len, 0xA5) == 0 {
            return Err(format!(
                "manifest row {row} frame {index} had no free buffer to poison"
            ));
        }
        let again_id = if viewer.file_bytes(id).is_some() {
            id
        } else {
            viewer.insert_file(bytes.to_vec()).ok_or_else(|| {
                format!("manifest row {row} frame {index} could not be posted again")
            })?
        };
        let reused_before = viewer.buffer_claims().0;
        let (second, _) = preview_held(viewer, again_id, request, &DisplayHeaders::default(), None);
        if second.status != 200 {
            return Err(format!(
                "manifest row {row} frame {index} recycled preview status was {}",
                second.status
            ));
        }
        if let Some(diff) = first_grey_diff(&second.body, fresh_grey) {
            return Err(format!(
                "manifest row {row} frame {index} recycled grey differed at {diff}"
            ));
        }
        let (addr, len) = viewer.cached_sample(again_id, index).ok_or_else(|| {
            format!("manifest row {row} frame {index} was not cached after reuse")
        })?;
        if addr != parked || len != sample_len {
            return Err(format!(
                "manifest row {row} frame {index} recycled pointer {addr} length {len}"
            ));
        }
        if viewer.buffer_claims().0 <= reused_before {
            return Err(format!(
                "manifest row {row} frame {index} allocated a new sample buffer"
            ));
        }
        let _ = viewer.evict_frame_to_free_list(again_id, index);
        Ok(())
    }

    fn first_grey_diff(got: &[u8], fresh: &[u8]) -> Option<usize> {
        if got.len() != fresh.len() {
            return Some(got.len().min(fresh.len()));
        }
        got.iter()
            .zip(fresh.iter())
            .position(|(left, right)| left != right)
    }

    fn wait_for_preview(viewer: &Viewer, before: u64) -> Result<(), String> {
        let started = std::time::Instant::now();
        while viewer.preview_calls() == before {
            if started.elapsed() > Duration::from_secs(2) {
                return Err("a preview did not reach the held file".to_owned());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    fn post_bytes(addr: std::net::SocketAddr, bytes: &[u8]) -> Result<String, String> {
        let mut request = format!(
            "POST /file HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        request.extend_from_slice(bytes);
        read_http(addr, &request)
    }

    fn request_preview(addr: std::net::SocketAddr, id: &str) -> Result<String, String> {
        let request = format!(
            "POST /preview HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {id}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        read_http(addr, request.as_bytes())
    }

    fn request_headers(addr: std::net::SocketAddr, id: &str) -> Result<String, String> {
        let request = format!(
            "POST /headers HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {id}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        read_http(addr, request.as_bytes())
    }

    fn read_http(addr: std::net::SocketAddr, request: &[u8]) -> Result<String, String> {
        let mut stream = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        stream
            .write_all(request)
            .map_err(|error| error.to_string())?;
        let mut buf = Vec::new();
        let mut chunk = [0_u8; 4096];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    let Some(got) = chunk.get(..n) else {
                        return Err("the response read was short".to_owned());
                    };
                    buf.extend_from_slice(got);
                }
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut =>
                {
                    break;
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    fn status_is(response: &str, status: u16) -> bool {
        response.starts_with(&format!("HTTP/1.1 {status} "))
    }

    fn header_value(response: &str, name: &str) -> Option<String> {
        let header = response.split("\r\n\r\n").next().unwrap_or(response);
        for line in header.split("\r\n") {
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            if key.eq_ignore_ascii_case(name) {
                return Some(value.trim().to_owned());
            }
        }
        None
    }

    // PS3.3 C.11.2.1.2 LINEAR 128/256 maps 0..255 identically.
    // Smooth spreads a 160 impulse by weights 1,2,4 over 16.
    #[test]
    fn filter_preview_impulse() -> Result<(), String> {
        let (addr, _viewer) = grey_server(8)?;
        let mut file = grey_file_with(3, 3, |i| if i == 4 { 160 } else { 0 })?;
        let ask = |request: &[u8]| -> Result<Vec<u8>, String> {
            let mut result = Vec::new();
            send_bytes(addr, request)?
                .read_to_end(&mut result)
                .map_err(|e| e.to_string())?;
            Ok(result)
        };
        let window = "X-Ocelli-Window-Center: 128\r\nX-Ocelli-Window-Width: 256\r\n";
        let smooth = format!("{window}X-Ocelli-Filter: smooth:100\r\n");
        let id = post_id(addr, &file)?;
        let held = |headers: &str| ask(id_preview(&id, headers).as_bytes());
        let original = [0, 0, 0, 0, 160, 0, 0, 0, 0];
        let blurred = [10, 20, 10, 20, 40, 20, 10, 20, 10];
        expect_grey(&held(window)?, &original, "off")?;
        expect_grey(&held(&smooth)?, &blurred, "held smooth")?;
        expect_grey(
            &ask(&body_preview(&file, &smooth))?,
            &blurred,
            "posted smooth",
        )?;
        for extra in [
            "zoom:100",
            "smooth:0",
            "smooth:50\r\nX-Ocelli-Filter: denoise:50",
        ] {
            assert!(held(&format!("X-Ocelli-Filter: {extra}\r\n"))?.starts_with(b"HTTP/1.1 400"));
        }
        expect_grey(&held(window)?, &original, "off again")?;
        // Centre 208 shifts the display impulse down by 80.
        expect_grey(
            &held(&smooth.replace("128", "208"))?,
            &[5, 10, 5, 10, 20, 10, 5, 10, 5],
            "new window",
        )?;
        // C.7.5.1.1.2. Excluding the centre removes its contribution to all neighbours.
        let at = file
            .windows(4)
            .position(|b| b == [40, 0, 80, 16])
            .ok_or("centre")?;
        file.splice(at..at, [40, 0, 32, 1, 85, 83, 2, 0, 160, 0]);
        expect_grey(&ask(&body_preview(&file, &smooth))?, &original, "padding")
    }

    /// One Part 10 monochrome frame of `rows` by `columns`, 16-bit.
    fn grey_file(rows: u16, columns: u16) -> Result<Vec<u8>, String> {
        grey_file_with(rows, columns, |_| 50)
    }

    /// One Part 10 monochrome frame whose stored value at pixel `i` is
    /// `stored(i)`, 16-bit, window centre 40 and width 400.
    fn grey_file_with(
        rows: u16,
        columns: u16,
        stored: impl Fn(usize) -> u16,
    ) -> Result<Vec<u8>, String> {
        grey_file_windowed(rows, columns, stored, true)
    }

    /// [`grey_file_with`], with no Window Center and Width when `window` is
    /// false.
    fn grey_file_windowed(
        rows: u16,
        columns: u16,
        stored: impl Fn(usize) -> u16,
        window: bool,
    ) -> Result<Vec<u8>, String> {
        let short = |group: u16, element: u16, vr: [u8; 2], value: &[u8]| {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&group.to_le_bytes());
            bytes.extend_from_slice(&element.to_le_bytes());
            bytes.extend_from_slice(&vr);
            bytes.extend_from_slice(&u16::try_from(value.len()).unwrap_or(0).to_le_bytes());
            bytes.extend_from_slice(value);
            bytes
        };
        let long = |group: u16, element: u16, vr: [u8; 2], value: &[u8]| {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&group.to_le_bytes());
            bytes.extend_from_slice(&element.to_le_bytes());
            bytes.extend_from_slice(&vr);
            bytes.extend_from_slice(&[0, 0]);
            bytes.extend_from_slice(&u32::try_from(value.len()).unwrap_or(0).to_le_bytes());
            bytes.extend_from_slice(value);
            bytes
        };
        let pad = |text: &[u8]| {
            let mut text = text.to_vec();
            if !text.len().is_multiple_of(2) {
                text.push(b' ');
            }
            text
        };
        let ui = |text: &[u8]| {
            let mut text = text.to_vec();
            if !text.len().is_multiple_of(2) {
                text.push(0);
            }
            text
        };
        let mut data = Vec::new();
        data.extend(short(
            0x0008,
            0x0016,
            *b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.2"),
        ));
        data.extend(short(0x0008, 0x0018, *b"UI", &ui(b"2.25.216")));
        data.extend(short(0x0008, 0x0060, *b"CS", &pad(b"CT")));
        data.extend(short(0x0028, 0x0002, *b"US", &1_u16.to_le_bytes()));
        data.extend(short(0x0028, 0x0004, *b"CS", &pad(b"MONOCHROME2")));
        data.extend(short(0x0028, 0x0010, *b"US", &rows.to_le_bytes()));
        data.extend(short(0x0028, 0x0011, *b"US", &columns.to_le_bytes()));
        data.extend(short(0x0028, 0x0100, *b"US", &16_u16.to_le_bytes()));
        data.extend(short(0x0028, 0x0101, *b"US", &16_u16.to_le_bytes()));
        data.extend(short(0x0028, 0x0102, *b"US", &15_u16.to_le_bytes()));
        data.extend(short(0x0028, 0x0103, *b"US", &0_u16.to_le_bytes()));
        if window {
            data.extend(short(0x0028, 0x1050, *b"DS", &pad(b"40")));
            data.extend(short(0x0028, 0x1051, *b"DS", &pad(b"400")));
        }
        data.extend(short(0x0028, 0x1052, *b"DS", &pad(b"0")));
        data.extend(short(0x0028, 0x1053, *b"DS", &pad(b"1")));
        data.extend(short(0x0028, 0x1056, *b"CS", &pad(b"LINEAR")));
        let count = usize::from(rows) * usize::from(columns);
        let mut pixels = Vec::with_capacity(count * 2);
        for index in 0..count {
            pixels.extend_from_slice(&stored(index).to_le_bytes());
        }
        data.extend(long(0x7FE0, 0x0010, *b"OW", &pixels));
        let mut meta = Vec::new();
        meta.extend(long(0x0002, 0x0001, *b"OB", &[0, 1]));
        meta.extend(short(
            0x0002,
            0x0002,
            *b"UI",
            &ui(b"1.2.840.10008.5.1.4.1.1.2"),
        ));
        meta.extend(short(0x0002, 0x0003, *b"UI", &ui(b"2.25.216")));
        meta.extend(short(0x0002, 0x0010, *b"UI", &ui(b"1.2.840.10008.1.2.1")));
        meta.extend(short(0x0002, 0x0012, *b"UI", &ui(b"2.25.217")));
        let mut bytes = vec![0_u8; 128];
        bytes.extend_from_slice(b"DICM");
        bytes.extend(short(
            0x0002,
            0x0000,
            *b"UL",
            &u32::try_from(meta.len()).unwrap_or(0).to_le_bytes(),
        ));
        bytes.extend_from_slice(&meta);
        bytes.extend_from_slice(&data);
        Ok(bytes)
    }

    /// The byte position of an explicit VR OW element's value in a grey
    /// file: the marker `OW` plus its two reserved bytes, then the 4-byte
    /// length.
    fn ow_value_at(file: &[u8]) -> Result<usize, String> {
        let marker = *b"OW\0\0";
        let at = file
            .windows(marker.len())
            .position(|window| window == marker)
            .ok_or("the pixel data element was absent")?;
        Ok(at + 8)
    }

    /// A grey file whose Pixel Data element declares and carries only
    /// `keep` bytes, so the decoded sample source is shorter than the
    /// described frame.
    fn file_with_short_pixels(file: &[u8], keep: usize) -> Result<Vec<u8>, String> {
        let value_at = ow_value_at(file)?;
        let head = file
            .get(..value_at - 4)
            .ok_or("the pixel data header was short")?
            .to_vec();
        let mut out = head;
        out.extend_from_slice(&u32::try_from(keep).unwrap_or(0).to_le_bytes());
        out.extend_from_slice(
            file.get(value_at..value_at + keep)
                .ok_or("the pixel data value was short")?,
        );
        Ok(out)
    }

    /// A grey file with a Pixel Padding Range Limit and no Pixel Padding
    /// Value, so `read_padding` refuses with PaddingLimitWithoutValue and
    /// the frame's padding is unreadable, PS3.3 C.7.5.1.1.2.
    fn file_with_padding_limit_without_value(file: &[u8]) -> Result<Vec<u8>, String> {
        // The (0028,1052) element header starts two bytes before its element
        // number, at the group bytes, and the insertion point keeps the data
        // set in tag order.
        let marker = [0x52, 0x10, 0x44, 0x53];
        let at = file
            .windows(marker.len())
            .position(|window| window == marker)
            .ok_or("the rescale intercept element was absent")?
            .saturating_sub(2);
        let mut out = file
            .get(..at)
            .ok_or("the rescale intercept header was short")?
            .to_vec();
        out.extend_from_slice(&[0x28, 0x00, 0x21, 0x01, b'U', b'S', 2, 0, 1, 0]);
        out.extend_from_slice(file.get(at..).ok_or("the file tail was short")?);
        Ok(out)
    }

    /// F-277 AC6, the page tokens through `preview_frame`. A short pixel
    /// source is refused upstream of `file_window_of`, by the decode's
    /// frame index, which needs the described frame's bytes before the
    /// window is asked for, so the two short cases here pin the page's
    /// `Decode` token at that decode refusal and not at the F-277
    /// `FrameRead` mapping, whose coverage the direct `file_window_of` test
    /// in `preview.rs` carries, review pass 1 D2. An unreadable padding
    /// alone does go through the F-277 branch and refuses with the window
    /// token: the image's own window cannot be read, while the series
    /// window the page sends can still draw the frame.
    #[test]
    fn no_window_refusals_keep_the_page_tokens() -> Result<(), String> {
        let file = grey_file_windowed(8, 8, |at| u16::try_from(at).unwrap_or(0), false)?;
        let short = file_with_short_pixels(&file, 6)?;
        if let Err(error) = ocelli_dicom::parse_part10(&short) {
            return Err(format!("the short file did not parse: {error:?}"));
        }
        let refused = preview_frame(&short, FrameRequest::default());
        assert_eq!(refused.err(), Some(PreviewError::Decode));

        let padded = file_with_padding_limit_without_value(&file)?;
        let padded = file_with_short_pixels(&padded, 6)?;
        let refused = preview_frame(&padded, FrameRequest::default());
        assert_eq!(refused.err(), Some(PreviewError::Decode));

        // The unreadable padding alone refuses with the window token: the
        // image's own window cannot be read, so the draw refuses, while the
        // series window the page sends can still draw the frame.
        let padded = file_with_padding_limit_without_value(&file)?;
        let refused = preview_frame(&padded, FrameRequest::default());
        assert_eq!(refused.err(), Some(PreviewError::Window));
        Ok(())
    }

    fn send_late(addr: std::net::SocketAddr, headers: &str) -> Result<TcpStream, String> {
        let mut late = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        late.set_read_timeout(Some(Duration::from_secs(15)))
            .map_err(|error| error.to_string())?;
        late.write_all(headers.as_bytes())
            .map_err(|error| error.to_string())?;
        Ok(late)
    }

    /// Read one reply whole, failing past 15 s from `started`.
    fn read_late(
        late: TcpStream,
        started: std::time::Instant,
        name: &str,
    ) -> Result<String, String> {
        let reply = read_late_bytes(late, started, name)?;
        Ok(String::from_utf8_lossy(&reply).into_owned())
    }

    /// Read one reply whole as bytes, failing past 15 s from `started`.
    fn read_late_bytes(
        mut late: TcpStream,
        started: std::time::Instant,
        name: &str,
    ) -> Result<Vec<u8>, String> {
        let mut reply = Vec::new();
        let mut chunk = [0_u8; 64 * 1024];
        loop {
            match late.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    let Some(got) = chunk.get(..n) else {
                        return Err(format!("{name} read was short"));
                    };
                    reply.extend_from_slice(got);
                }
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock
                        || error.kind() == std::io::ErrorKind::TimedOut =>
                {
                    return Err(format!("{name} was never answered"));
                }
                Err(error) => return Err(error.to_string()),
            }
            if started.elapsed() > Duration::from_secs(15) {
                return Err(format!("{name} answered too late"));
            }
        }
        Ok(reply)
    }

    /// Grey-sized bytes the two workspaces may hold: each keeps native bytes
    /// of two greys and four bytes of scratch per pixel, twelve in all, and
    /// the cap holds two more, every grey a reply took from a worker and
    /// every grey a worker kept.
    const WORKSPACE_GREYS: usize = 14;

    /// Twenty clients that stop reading hold at most the cap's grey bytes,
    /// and a later preview is answered, never left waiting without end.
    #[test]
    fn twenty_stalled_readers_never_exceed_the_grey_cap() -> Result<(), String> {
        let file = grey_file(3000, 2900)?;
        let grey_len = preview_frame(&file, FrameRequest::default())
            .map_err(|error| format!("the file did not decode: {error}"))?
            .grey
            .len();
        // The stalled replies must be past two socket buffers to block.
        if grey_len <= 8 * 1024 * 1024 {
            return Err(format!("the grey was only {grey_len} bytes"));
        }
        // The cap is the formula's grey term, `P * N_max`, and this frame is
        // the formula's `N_max`.
        let cap = GREY_CAP;
        if cap != 2 * grey_len {
            return Err(format!("the cap {cap} is not two greys of {grey_len}"));
        }

        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::server(ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        }));
        let serving = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, serving);
        });
        let preview_headers = |id: &str| {
            format!(
                "POST /preview HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {id}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
        };
        let posted = post_bytes(addr, &file)?;
        if !status_is(&posted, 200) {
            return Err("the file was not accepted".to_owned());
        }
        let id = header_value(&posted, "X-Ocelli-File")
            .ok_or("the file id was missing")?
            .trim()
            .to_owned();
        let headers = preview_headers(&id);

        // Twenty clients ask and never read. Their greys would be twenty
        // times the cap without it.
        let mut stalls = Vec::new();
        for _ in 0..20 {
            let mut stall = TcpStream::connect(addr).map_err(|error| error.to_string())?;
            stall
                .write_all(headers.as_bytes())
                .map_err(|error| error.to_string())?;
            stalls.push(stall);
            std::thread::sleep(Duration::from_millis(100));
        }
        // Sample the outstanding replies while the clients still refuse to read.
        std::thread::sleep(Duration::from_secs(2));
        for _ in 0..20 {
            let census = viewer.memory_census();
            if census.grey > cap {
                return Err(format!(
                    "the replies and returned buffers held {} grey bytes over {cap}",
                    census.grey
                ));
            }
            // `workspace` counts every grey a reply took from a worker, so
            // it sees greys the gate's own counter would miss. Twenty
            // unbounded replies would be twenty greys here.
            if census.workspace > WORKSPACE_GREYS * grey_len {
                return Err(format!(
                    "the workspaces held {} bytes, over {WORKSPACE_GREYS} greys",
                    census.workspace
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }

        // A second file, posted now, has no decoded frame yet. Its preview
        // decodes and then meets the full cap. While it waits, its frame is
        // in the cache and nothing it decoded is in flight.
        let before = census_until(
            &viewer,
            Duration::from_secs(5),
            "the original stalls filled the grey cap and settled",
            |census| census.grey_replies == cap && census.frames != 0 && census.inflight == 0,
        )?;
        let fresh_posted = post_bytes(addr, &file)?;
        let fresh_id = header_value(&fresh_posted, "X-Ocelli-File")
            .ok_or("the second file id was missing")?
            .trim()
            .to_owned();
        let started = std::time::Instant::now();
        let late = send_late(addr, &headers)?;
        let late_fresh = send_late(addr, &preview_headers(&fresh_id))?;
        // A cache insertion can be visible before its worker releases the
        // in-flight sample charge. Observe both parts of the settled state.
        census_until(
            &viewer,
            Duration::from_secs(5),
            "the fresh frame cached without charge while the grey cap stayed full",
            |census| {
                census.frames > before.frames && census.grey_replies == cap && census.inflight == 0
            },
        )?;
        std::thread::sleep(Duration::from_millis(300));
        let waiting_now = viewer.memory_census();
        if waiting_now.grey_replies != cap || waiting_now.inflight != 0 {
            return Err(format!(
                "a waiting preview held {} of {cap} reply bytes and {} in-flight bytes",
                waiting_now.grey_replies, waiting_now.inflight
            ));
        }
        // Capacity frees only once the stalled writes fail.
        drop(stalls);
        for (name, stream) in [
            ("the later preview", late),
            ("the fresh preview", late_fresh),
        ] {
            let text = read_late(stream, started, name)?;
            if !text.starts_with("HTTP/1.1 200 ") && !text.starts_with("HTTP/1.1 503 ") {
                return Err(format!(
                    "{name} answered {}",
                    text.lines().next().unwrap_or("")
                ));
            }
        }
        // Every reply is written or abandoned now, so no reply holds grey.
        // A claim leaked on any path above stays counted.
        replies_settle(&viewer, "the twenty stalls")?;
        let census = viewer.memory_census();
        if census.grey > cap {
            return Err(format!(
                "the returned buffers held {} over {cap}",
                census.grey
            ));
        }
        Ok(())
    }

    /// A process server on an ephemeral port, and the viewer behind it.
    fn grey_server(cache_mib: usize) -> Result<(std::net::SocketAddr, Arc<Viewer>), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::server(ViewerConfig {
            cache_bytes: cache_mib * 1024 * 1024,
        }));
        let serving = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, serving);
        });
        Ok((addr, viewer))
    }

    fn post_id(addr: std::net::SocketAddr, file: &[u8]) -> Result<String, String> {
        let posted = post_bytes(addr, file)?;
        if !status_is(&posted, 200) {
            return Err("the file was not accepted".to_owned());
        }
        header_value(&posted, "X-Ocelli-File").ok_or_else(|| "the file id was missing".to_owned())
    }

    fn id_preview(id: &str, extra: &str) -> String {
        format!(
            "POST /preview HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {id}\r\n{extra}Content-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }

    fn body_preview(file: &[u8], extra: &str) -> Vec<u8> {
        let mut request = format!(
            "POST /preview HTTP/1.1\r\nHost: 127.0.0.1\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n",
            file.len()
        )
        .into_bytes();
        request.extend_from_slice(file);
        request
    }

    fn send_bytes(addr: std::net::SocketAddr, request: &[u8]) -> Result<TcpStream, String> {
        let mut late = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        late.set_read_timeout(Some(Duration::from_secs(15)))
            .map_err(|error| error.to_string())?;
        late.write_all(request).map_err(|error| error.to_string())?;
        Ok(late)
    }

    /// A window width of zero passes the request checks and the LUT chain
    /// refuses it at the render, PS3.3 C.11.2.1.2 requiring a width of at
    /// least 1.
    const ZERO_WIDTH: &str = "X-Ocelli-Window-Center: 40\r\nX-Ocelli-Window-Width: 0\r\n";

    /// Poll the census until `ready` holds, failing after `limit`.
    fn census_until(
        viewer: &Viewer,
        limit: Duration,
        what: &str,
        ready: impl Fn(&crate::held::MemoryCensus) -> bool,
    ) -> Result<crate::held::MemoryCensus, String> {
        let started = std::time::Instant::now();
        loop {
            let census = viewer.memory_census();
            if ready(&census) {
                return Ok(census);
            }
            if started.elapsed() > limit {
                return Err(format!(
                    "{what}: grey {} replies {} inflight {} after {limit:?}",
                    census.grey, census.grey_replies, census.inflight
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// No reply holds grey and no request waits, within five seconds.
    fn replies_settle(viewer: &Viewer, what: &str) -> Result<(), String> {
        census_until(viewer, Duration::from_secs(5), what, |census| {
            census.grey_replies == 0
        })?;
        let started = std::time::Instant::now();
        while viewer.grey_gate().waiting() > 0 {
            if started.elapsed() > Duration::from_secs(5) {
                return Err(format!("{what}: a request still counted as waiting"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    fn waiters_reach(viewer: &Viewer, count: usize) -> Result<(), String> {
        let started = std::time::Instant::now();
        while viewer.grey_gate().waiting() < count {
            if started.elapsed() > Duration::from_secs(20) {
                return Err(format!(
                    "{} requests waited for grey room, not {count}",
                    viewer.grey_gate().waiting()
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }

    /// Two clients that never read fill the grey cap with two 3000 by 2900
    /// greys. A reply that size is past two socket buffers, so it blocks.
    fn fill_grey_cap(
        addr: std::net::SocketAddr,
        viewer: &Viewer,
    ) -> Result<Vec<TcpStream>, String> {
        let file = grey_file(3000, 2900)?;
        let id = post_id(addr, &file)?;
        let mut stalls = Vec::new();
        for _ in 0..2 {
            let mut stall = TcpStream::connect(addr).map_err(|error| error.to_string())?;
            stall
                .write_all(id_preview(&id, "").as_bytes())
                .map_err(|error| error.to_string())?;
            stalls.push(stall);
        }
        // The stalled replies' frame is cached and nothing is in flight.
        census_until(
            viewer,
            Duration::from_secs(30),
            "the two stalls",
            |census| census.grey_replies == GREY_CAP && census.inflight == 0,
        )?;
        Ok(stalls)
    }

    fn expect_status(text: &str, status: u16, name: &str) -> Result<(), String> {
        if status_is(text, status) {
            return Ok(());
        }
        Err(format!(
            "{name} answered {}, not {status}",
            text.lines().next().unwrap_or("")
        ))
    }

    /// A held preview that waited for grey room and then finds its file gone
    /// answers 410 and gives the room back.
    #[test]
    fn a_frame_gone_after_the_grey_wait_releases_its_room() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let small_id = post_id(addr, &small)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let started = std::time::Instant::now();
        let waiter = send_late(addr, &id_preview(&small_id, ""))?;
        waiters_reach(&viewer, 1)?;
        let id = FileId::parse(&small_id).ok_or("the small id did not parse")?;
        let _ = viewer.forget(&[id]);
        drop(stalls);
        let text = read_late(waiter, started, "the waiting preview")?;
        expect_status(&text, 410, "the waiting preview")?;
        replies_settle(&viewer, "after the gone frame")
    }

    /// A render the LUT chain refuses gives its grey back, for a fresh
    /// decode, a cached frame and the body form.
    #[test]
    fn a_refused_render_releases_its_grey() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let id = post_id(addr, &small)?;
        let held = id_preview(&id, ZERO_WIDTH).into_bytes();
        for (name, request) in [
            ("a fresh decode", held.clone()),
            ("a cached frame", held),
            ("the body form", body_preview(&small, ZERO_WIDTH)),
        ] {
            let text = read_http(addr, &request)?;
            expect_status(&text, 400, name)?;
            replies_settle(&viewer, name)?;
        }
        Ok(())
    }

    /// A render refused after the wait for grey room gives the room back,
    /// held and body form, and the body form's samples leave inflight.
    #[test]
    fn a_refused_render_after_the_grey_wait_releases_its_room() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let id = post_id(addr, &small)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let started = std::time::Instant::now();
        let held = send_late(addr, &id_preview(&id, ZERO_WIDTH))?;
        let body = send_bytes(addr, &body_preview(&small, ZERO_WIDTH))?;
        waiters_reach(&viewer, 2)?;
        drop(stalls);
        expect_status(&read_late(held, started, "held")?, 400, "the held form")?;
        expect_status(&read_late(body, started, "body")?, 400, "the body form")?;
        replies_settle(&viewer, "after the refused renders")?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "inflight",
            |census| census.inflight == 0,
        )?;
        Ok(())
    }

    /// A client that leaves while its preview waits for grey room holds
    /// nothing afterwards: no room, no wait and, for the body form, no
    /// decoded samples in flight.
    #[test]
    fn a_wait_that_fails_releases_its_samples_and_its_wait() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let id = post_id(addr, &small)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let held = send_late(addr, &id_preview(&id, ""))?;
        let body = send_bytes(addr, &body_preview(&small, ""))?;
        waiters_reach(&viewer, 2)?;
        drop(held);
        drop(body);
        // Only the two stalled replies hold grey now.
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "the left waiters",
            |census| census.inflight == 0 && census.grey_replies == GREY_CAP,
        )?;
        let started = std::time::Instant::now();
        while viewer.grey_gate().waiting() > 0 {
            if started.elapsed() > Duration::from_secs(5) {
                return Err("a client that left still counted as waiting".to_owned());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(stalls);
        replies_settle(&viewer, "after the stalls")
    }

    /// A decode slot refused after the wait gives the room back, held and
    /// body form.
    #[test]
    fn a_refused_decode_slot_after_the_grey_wait_releases_its_room() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let id = post_id(addr, &small)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let started = std::time::Instant::now();
        let held = send_late(addr, &id_preview(&id, ""))?;
        let body = send_bytes(addr, &body_preview(&small, ""))?;
        waiters_reach(&viewer, 2)?;
        viewer.shut_decode_workers();
        drop(stalls);
        expect_status(&read_late(held, started, "held")?, 503, "the held form")?;
        expect_status(&read_late(body, started, "body")?, 503, "the body form")?;
        replies_settle(&viewer, "after the refused slots")?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "inflight",
            |census| census.inflight == 0,
        )?;
        Ok(())
    }

    /// With the decode workers gone, the stalled replies, the waiters and the
    /// workers' returned buffers all give their grey back.
    #[test]
    fn dead_decode_workers_release_every_grey() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let id = post_id(addr, &small)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let started = std::time::Instant::now();
        let held = send_late(addr, &id_preview(&id, ""))?;
        let body = send_bytes(addr, &body_preview(&small, ""))?;
        waiters_reach(&viewer, 2)?;
        viewer.stop_decode_workers();
        drop(stalls);
        expect_status(&read_late(held, started, "held")?, 503, "the held form")?;
        expect_status(&read_late(body, started, "body")?, 503, "the body form")?;
        replies_settle(&viewer, "after the workers stopped")?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "all grey",
            |census| census.grey == 0 && census.inflight == 0,
        )?;
        Ok(())
    }

    /// A reply written after its worker is gone cannot be kept, so its grey
    /// is freed and stops counting.
    #[test]
    fn a_grey_returned_to_a_dead_worker_stops_counting() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let file = grey_file(3000, 2900)?;
        let id = post_id(addr, &file)?;
        let started = std::time::Instant::now();
        let client = send_late(addr, &id_preview(&id, ""))?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(30),
            "the slow reader",
            |census| census.grey_replies == N_MAX_PIXELS,
        )?;
        viewer.stop_decode_workers();
        expect_status(
            &read_late(client, started, "the slow reader")?,
            200,
            "the slow reader",
        )?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "all grey",
            |census| census.grey == 0,
        )?;
        Ok(())
    }

    /// A written grey stays with its worker and counts under the cap.
    #[test]
    fn a_written_grey_kept_by_its_worker_counts_under_the_cap() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let file = grey_file(3000, 2900)?;
        let id = post_id(addr, &file)?;
        let started = std::time::Instant::now();
        let client = send_late(addr, &id_preview(&id, ""))?;
        expect_status(
            &read_late(client, started, "the preview")?,
            200,
            "the preview",
        )?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "the kept grey",
            |census| census.grey_replies == 0 && census.grey == N_MAX_PIXELS,
        )?;
        Ok(())
    }

    /// Returned buffers that fill the cap are freed for a grey that waits.
    #[test]
    fn returned_buffers_make_room_for_a_waiting_grey() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        // 9,000,000 grey bytes: a returned 8,700,000 byte buffer is too small
        // to reuse, and both returned buffers leave no room beside them.
        let file = grey_file(3000, 3000)?;
        let id = post_id(addr, &file)?;
        for worker in 0..2 {
            if !viewer.park_returned_grey(worker, N_MAX_PIXELS) {
                return Err(format!("worker {worker} kept no grey"));
            }
        }
        if viewer.memory_census().grey != GREY_CAP {
            return Err("the returned buffers did not fill the cap".to_owned());
        }
        let started = std::time::Instant::now();
        let client = send_late(addr, &id_preview(&id, ""))?;
        expect_status(
            &read_late(client, started, "the large grey")?,
            200,
            "the large grey",
        )?;
        replies_settle(&viewer, "after the large grey")?;
        if viewer.memory_census().grey > GREY_CAP {
            return Err("the grey went over the cap".to_owned());
        }
        Ok(())
    }

    /// A returned buffer more than twice a grey is freed before that grey is
    /// rendered, so a small grey does not keep a large frame's room.
    #[test]
    fn a_small_grey_frees_an_oversized_returned_buffer() -> Result<(), String> {
        let (addr, viewer) = grey_server(64)?;
        let small = grey_file(512, 512)?;
        let id = post_id(addr, &small)?;
        // Two 4,000,000 byte buffers leave room beside them, so the preview
        // never waits and no buffer is freed for a waiter.
        for worker in 0..2 {
            if !viewer.park_returned_grey(worker, 4_000_000) {
                return Err(format!("worker {worker} kept no grey"));
            }
        }
        expect_status(&request_preview(addr, &id)?, 200, "the small preview")?;
        // One worker still keeps 4,000,000 bytes. The other freed its buffer
        // and keeps the 512 by 512 grey it rendered.
        census_until(
            viewer.as_ref(),
            Duration::from_secs(5),
            "the swap",
            |census| census.grey_replies == 0 && census.grey == 4_000_000 + 512 * 512,
        )?;
        Ok(())
    }

    /// The 4740 by 5928 frame of the operator answer, over the design size.
    const BIG: (u16, u16) = (4740, 5928);
    const BIG_LEN: usize = 4740 * 5928;
    /// 3000 by 5801 is 17,403,000 grey bytes, 3,000 over the cap, and is the
    /// smallest frame over the design size these tests use.
    const OVER: (u16, u16) = (3000, 5801);
    const OVER_LEN: usize = 3000 * 5801;

    /// A frame of `size` whose stored values step through 0 to 400 from
    /// `offset`, so its grey spans the whole 40 / 400 window.
    fn varied_file(size: (u16, u16), offset: usize) -> Result<Vec<u8>, String> {
        grey_file_with(size.0, size.1, |index| {
            u16::try_from((index + offset) % 401).unwrap_or(0)
        })
    }

    /// The grey a fresh decode of `file` draws, with no cache and no gate.
    fn fresh_grey(file: &[u8]) -> Result<Vec<u8>, String> {
        preview_frame(file, FrameRequest::default())
            .map(|preview| preview.grey)
            .map_err(|error| format!("the file did not decode: {error}"))
    }

    /// A 200 whose body is exactly `expected`.
    fn expect_grey(reply: &[u8], expected: &[u8], name: &str) -> Result<(), String> {
        let head_end = header_end_at(reply).ok_or_else(|| format!("{name} had no header"))?;
        let head = String::from_utf8_lossy(reply.get(..head_end).unwrap_or(&[])).into_owned();
        expect_status(&head, 200, name)?;
        let body = reply.get(head_end..).unwrap_or(&[]);
        if body != expected {
            return Err(format!(
                "{name} grey was {} bytes and differed from a fresh decode of {} bytes",
                body.len(),
                expected.len()
            ));
        }
        Ok(())
    }

    /// Read `client` on its own thread, so replies that block on each other
    /// are all read.
    fn read_aside(
        client: TcpStream,
        started: std::time::Instant,
        name: &'static str,
    ) -> std::thread::JoinHandle<Result<Vec<u8>, String>> {
        std::thread::spawn(move || read_late_bytes(client, started, name))
    }

    fn joined(handle: std::thread::JoinHandle<Result<Vec<u8>, String>>) -> Result<Vec<u8>, String> {
        handle
            .join()
            .map_err(|_| "a reader thread panicked".to_owned())?
    }

    /// Wait long enough for an admission that should not happen, then check
    /// the unwritten replies still hold `held` grey bytes.
    fn replies_stay(viewer: &Viewer, held: usize, what: &str) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(300));
        let census = viewer.memory_census();
        if census.grey_replies != held {
            return Err(format!(
                "{what}: replies held {} grey bytes, not {held}",
                census.grey_replies
            ));
        }
        Ok(())
    }

    /// A frame over the design size draws, held and body form, its grey is
    /// the grey of a fresh decode, and its worker does not keep it after the
    /// write.
    #[test]
    fn a_frame_over_the_design_size_draws_its_fresh_grey() -> Result<(), String> {
        let (addr, viewer) = grey_server(256)?;
        let file = varied_file(BIG, 0)?;
        let expected = fresh_grey(&file)?;
        if expected.len() != BIG_LEN || BIG_LEN <= GREY_CAP {
            return Err(format!("the grey was {} bytes", expected.len()));
        }
        let id = post_id(addr, &file)?;
        viewer.grey_gate().reset_peak();
        for (name, request) in [
            ("the held form", id_preview(&id, "").into_bytes()),
            ("the cached frame", id_preview(&id, "").into_bytes()),
            ("the body form", body_preview(&file, "")),
        ] {
            let started = std::time::Instant::now();
            let reply = read_late_bytes(send_bytes(addr, &request)?, started, name)?;
            expect_grey(&reply, &expected, name)?;
            census_until(viewer.as_ref(), Duration::from_secs(5), name, |census| {
                census.grey == 0 && census.grey_replies == 0
            })?;
        }
        let peak = viewer.grey_gate().peak();
        if peak != BIG_LEN {
            return Err(format!("the grey peak was {peak}, not {BIG_LEN}"));
        }
        Ok(())
    }

    /// While a frame over the design size is held, a normal preview waits,
    /// and it is served once that grey is released.
    #[test]
    fn a_preview_waits_while_a_frame_over_the_design_size_is_held() -> Result<(), String> {
        let (addr, viewer) = grey_server(256)?;
        let big = varied_file(BIG, 0)?;
        let big_id = post_id(addr, &big)?;
        let small = grey_file(512, 512)?;
        let small_id = post_id(addr, &small)?;
        // A client that never reads holds the large grey.
        let stall = send_late(addr, &id_preview(&big_id, ""))?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(30),
            "the large stall",
            |census| census.grey_replies == BIG_LEN,
        )?;
        let started = std::time::Instant::now();
        let waiter = send_late(addr, &id_preview(&small_id, ""))?;
        waiters_reach(&viewer, 1)?;
        replies_stay(&viewer, BIG_LEN, "beside the large grey")?;
        drop(stall);
        let text = read_late(waiter, started, "the waiting preview")?;
        expect_status(&text, 200, "the waiting preview")?;
        replies_settle(&viewer, "after the large grey")
    }

    /// Two frames over the design size requested together are served one
    /// after the other, and the grey held never passes one of them.
    #[test]
    fn two_frames_over_the_design_size_draw_one_after_the_other() -> Result<(), String> {
        let (addr, viewer) = grey_server(256)?;
        let first = varied_file(OVER, 0)?;
        let second = varied_file(OVER, 7)?;
        let first_grey = fresh_grey(&first)?;
        let second_grey = fresh_grey(&second)?;
        if first_grey == second_grey {
            return Err("the two frames drew the same grey".to_owned());
        }
        let first_id = post_id(addr, &first)?;
        let second_id = post_id(addr, &second)?;
        viewer.grey_gate().reset_peak();
        let started = std::time::Instant::now();
        let one = send_late(addr, &id_preview(&first_id, ""))?;
        let two = send_late(addr, &id_preview(&second_id, ""))?;
        // Neither client reads yet, so the one admitted blocks in its write
        // and the other must be waiting.
        census_until(
            viewer.as_ref(),
            Duration::from_secs(30),
            "the first admission",
            |census| census.grey_replies == OVER_LEN,
        )?;
        waiters_reach(&viewer, 1)?;
        replies_stay(&viewer, OVER_LEN, "two large greys")?;
        let one = read_aside(one, started, "the first large frame");
        let two = read_aside(two, started, "the second large frame");
        expect_grey(&joined(one)?, &first_grey, "the first large frame")?;
        expect_grey(&joined(two)?, &second_grey, "the second large frame")?;
        replies_settle(&viewer, "after the two large frames")?;
        let peak = viewer.grey_gate().peak();
        if peak != OVER_LEN {
            return Err(format!("the grey peak was {peak}, not {OVER_LEN}"));
        }
        Ok(())
    }

    /// A frame over the design size that meets normal greys waits until
    /// they drain, then draws.
    #[test]
    fn a_frame_over_the_design_size_waits_for_normal_greys_to_drain() -> Result<(), String> {
        let (addr, viewer) = grey_server(256)?;
        let over = varied_file(OVER, 0)?;
        let expected = fresh_grey(&over)?;
        let over_id = post_id(addr, &over)?;
        let stalls = fill_grey_cap(addr, &viewer)?;
        let started = std::time::Instant::now();
        let client = send_late(addr, &id_preview(&over_id, ""))?;
        waiters_reach(&viewer, 1)?;
        replies_stay(&viewer, GREY_CAP, "beside the normal greys")?;
        drop(stalls);
        let reply = read_late_bytes(client, started, "the large frame")?;
        expect_grey(&reply, &expected, "the large frame")?;
        replies_settle(&viewer, "after the large frame")
    }

    /// Once a frame over the design size waits, normal previews that arrive
    /// after it queue behind it, so a stream of them cannot keep it waiting.
    /// They are all served after it.
    #[test]
    fn normal_previews_do_not_starve_a_waiting_large_frame() -> Result<(), String> {
        let (addr, viewer) = grey_server(256)?;
        let normal = grey_file(3000, 2900)?;
        let normal_id = post_id(addr, &normal)?;
        let small = grey_file(512, 512)?;
        let small_id = post_id(addr, &small)?;
        let over = varied_file(OVER, 0)?;
        let expected = fresh_grey(&over)?;
        let over_id = post_id(addr, &over)?;
        // One normal grey held by a client that never reads.
        let stall = send_late(addr, &id_preview(&normal_id, ""))?;
        census_until(
            viewer.as_ref(),
            Duration::from_secs(30),
            "the normal stall",
            |census| census.grey_replies == N_MAX_PIXELS,
        )?;
        let started = std::time::Instant::now();
        let large = send_late(addr, &id_preview(&over_id, ""))?;
        waiters_reach(&viewer, 1)?;
        // A stream of normal previews, each of which fits beside the stall.
        let mut stream = vec![send_late(addr, &id_preview(&normal_id, ""))?];
        for _ in 0..4 {
            stream.push(send_late(addr, &id_preview(&small_id, ""))?);
        }
        waiters_reach(&viewer, 6)?;
        replies_stay(&viewer, N_MAX_PIXELS, "while the large frame waits")?;
        drop(stall);
        let readers: Vec<_> = stream
            .into_iter()
            .map(|client| read_aside(client, started, "a normal preview"))
            .collect();
        let reply = read_late_bytes(large, started, "the large frame")?;
        expect_grey(&reply, &expected, "the large frame")?;
        for reader in readers {
            let reply = joined(reader)?;
            expect_status(&String::from_utf8_lossy(&reply), 200, "a normal preview")?;
        }
        replies_settle(&viewer, "after the stream")?;
        let peak = viewer.grey_gate().peak();
        if peak > GREY_CAP.max(OVER_LEN) {
            return Err(format!("the grey peak was {peak}"));
        }
        Ok(())
    }

    /// Two clients that read every reply loop two different frames over the
    /// design size. A small preview sent while they loop waits behind the
    /// requests that arrived before it, and is served well before the write
    /// timeout. Pass 7 measured a 503 at 60 s here.
    #[test]
    fn looping_large_frames_do_not_starve_a_small_preview() -> Result<(), String> {
        let (addr, viewer) = grey_server(256)?;
        let first_id = post_id(addr, &varied_file(OVER, 0)?)?;
        let second_id = post_id(addr, &varied_file(OVER, 7)?)?;
        let small_id = post_id(addr, &grey_file(512, 512)?)?;
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let served = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut loops = Vec::new();
        for id in [first_id, second_id] {
            let stop = Arc::clone(&stop);
            let served = Arc::clone(&served);
            loops.push(std::thread::spawn(move || -> Result<(), String> {
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let started = std::time::Instant::now();
                    let client = send_late(addr, &id_preview(&id, ""))?;
                    let reply = read_late_bytes(client, started, "a large frame")?;
                    let head = reply.get(..reply.len().min(64)).unwrap_or(&[]);
                    expect_status(&String::from_utf8_lossy(head), 200, "a large frame")?;
                    served.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                Ok(())
            }));
        }
        // Both loops have been served more than once, so they overlap.
        let warm = std::time::Instant::now();
        while served.load(std::sync::atomic::Ordering::Relaxed) < 4 {
            if warm.elapsed() > Duration::from_secs(60) {
                return Err("the large frames were not served four times".to_owned());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let started = std::time::Instant::now();
        let small = send_late(addr, &id_preview(&small_id, ""))
            .and_then(|client| read_late(client, started, "the small preview"));
        let waited = started.elapsed();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for handle in loops {
            handle
                .join()
                .map_err(|_| "a loop thread panicked".to_owned())??;
        }
        expect_status(&small?, 200, "the small preview")?;
        if waited > Duration::from_secs(10) {
            return Err(format!("the small preview waited {waited:?}"));
        }
        replies_settle(&viewer, "after the loops")
    }

    /// A waiter that leaves the queue at its deadline wakes the next one,
    /// which is admitted at once. The poll here is 20 s, so only the wake
    /// from the departing place can admit the next waiter inside 5 s.
    #[test]
    fn a_waiter_that_leaves_wakes_the_next_without_the_poll() -> Result<(), String> {
        let gate = Arc::new(GreyGate::new(100));
        let held = gate
            .admit(None, 60, 0)
            .map_err(|_| "no room for 60".to_owned())?;
        // The head needs 60 beside 60 and cannot fit. The next needs 30,
        // which fits, but it is not at the head.
        let head = gate.enter_wait(60);
        let next = gate.enter_wait(30);
        let poll = Duration::from_secs(20);
        let head_gate = Arc::clone(&gate);
        let head_thread = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_millis(300);
            wait_for_grey_until(&head_gate, head, None, deadline, poll).is_some()
        });
        let next_gate = Arc::clone(&gate);
        let (tx, rx) = std::sync::mpsc::channel();
        let started = Instant::now();
        std::thread::spawn(move || {
            let deadline = Instant::now() + poll;
            let claim = wait_for_grey_until(&next_gate, next, None, deadline, poll);
            let admitted = claim.is_some();
            drop(claim);
            let _ = tx.send(admitted);
        });
        let admitted = rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| format!("the next waiter slept {:?}", started.elapsed()))?;
        if !admitted {
            return Err("the next waiter was refused".to_owned());
        }
        if head_thread
            .join()
            .map_err(|_| "the head thread panicked".to_owned())?
        {
            return Err("the head was admitted beside 60".to_owned());
        }
        drop(held);
        if gate.waiting() != 0 || gate.held() != (0, 0) {
            return Err(format!(
                "{} waiting and {:?} held at the end",
                gate.waiting(),
                gate.held()
            ));
        }
        Ok(())
    }

    /// An admission at the head wakes the next waiter, which fits too and is
    /// admitted at once. The poll here is 20 s, as above.
    #[test]
    fn an_admission_at_the_head_wakes_the_next_without_the_poll() -> Result<(), String> {
        let gate = Arc::new(GreyGate::new(100));
        let held = gate
            .admit(None, 60, 0)
            .map_err(|_| "no room for 60".to_owned())?;
        let head = gate.enter_wait(20);
        let next = gate.enter_wait(10);
        let poll = Duration::from_secs(20);
        let next_gate = Arc::clone(&gate);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let deadline = Instant::now() + poll;
            let claim = wait_for_grey_until(&next_gate, next, None, deadline, poll);
            let admitted = claim.is_some();
            drop(claim);
            let _ = tx.send(admitted);
        });
        // The next waiter is asleep behind the head before the head goes in.
        std::thread::sleep(Duration::from_millis(200));
        let started = Instant::now();
        let head_claim = gate
            .wait_turn(&head, Duration::ZERO)
            .ok_or("the head was not admitted")?;
        let admitted = rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| format!("the next waiter slept {:?}", started.elapsed()))?;
        if !admitted {
            return Err("the next waiter was refused".to_owned());
        }
        drop(head_claim);
        drop(head);
        drop(held);
        if gate.waiting() != 0 || gate.held() != (0, 0) {
            return Err(format!(
                "{} waiting and {:?} held at the end",
                gate.waiting(),
                gate.held()
            ));
        }
        Ok(())
    }

    /// A render over the cap that fails after its grey buffer was sized
    /// leaves no buffer on the worker and nothing counted.
    #[test]
    fn a_failed_render_over_the_cap_keeps_no_buffer() -> Result<(), String> {
        let file = varied_file(OVER, 0)?;
        let mut native = Vec::new();
        let mut samples = Vec::new();
        let mut held = decode_held(
            &file,
            0,
            &mut native,
            &mut samples,
            &mut |_| {},
            &mut |len, _| Vec::with_capacity(len),
        )
        .map_err(|error| format!("the frame did not decode: {error}"))?;
        // Half the samples pass every check before the grey is sized, then
        // the per-sample map refuses them.
        let crate::preview::HeldPixels::Packed(packed) = &mut held.pixels else {
            return Err("expected packed fixture".to_owned());
        };
        let half = packed.samples.len() / 2;
        packed.samples.truncate(half);
        let gate = Arc::new(GreyGate::new(GREY_CAP));
        let worker_gate = Arc::clone(&gate);
        // A fresh thread has an empty workspace, as a new worker does.
        let (refused, left) = std::thread::spawn(move || {
            let rendered = render_capped(&held, FrameRequest::default(), &worker_gate, None, None);
            let refused = match rendered {
                Capped::Rendered(done) => done.0.is_err() && done.1.is_none(),
                Capped::Full(_) => false,
            };
            (
                refused,
                with_decode_workspace(|workspace| workspace.grey.capacity()),
            )
        })
        .join()
        .map_err(|_| "the render thread panicked".to_owned())?;
        if !refused {
            return Err("the short frame was not refused".to_owned());
        }
        if left != 0 || gate.held() != (0, 0) {
            return Err(format!(
                "the worker kept {left} bytes and the gate held {:?}",
                gate.held()
            ));
        }
        Ok(())
    }

    /// F-227 AC14. A series window is pooled once per `/series-window`
    /// request and never per `/preview`, which only reads the strings the
    /// page sends back. Two files of stored 1 to 64 and 65 to 128, no window,
    /// slope 1: n = 128, ranks ceil(1.28) = 2 and ceil(126.72) = 127, so the
    /// window runs from 2 to 127, centre 64.5, width 125.
    #[test]
    fn the_series_window_is_not_recomputed_per_preview() -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::new(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        }));
        let serving = Arc::clone(&viewer);
        std::thread::spawn(move || {
            let _ = serve_on(listener, serving);
        });
        let mut ids = Vec::new();
        for first in [1_u16, 65] {
            let file =
                grey_file_windowed(8, 8, |at| first + u16::try_from(at).unwrap_or(0), false)?;
            let posted = post_bytes(addr, &file)?;
            ids.push(header_value(&posted, "X-Ocelli-File").ok_or("the file id was missing")?);
        }
        let [first, second] = ids.as_slice() else {
            return Err("two files were not posted".to_owned());
        };
        let body = format!("{first} 0\n{second} 0\n");
        let request = format!(
            "POST /series-window HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        // Counted where a pool is built, so a pool made on the preview path
        // is seen. A delta, because the counter is the process's.
        let generation = FileId::parse(first)
            .ok_or("the file id did not parse")?
            .generation;
        let pools = || crate::series_window::pools_for(generation);
        let before = pools();
        let reply = read_http(addr, request.as_bytes())?;
        if !status_is(&reply, 200) || pools() - before != 1 {
            return Err(format!(
                "one request made {} pools: {reply}",
                pools() - before
            ));
        }
        let json = reply.split("\r\n\r\n").nth(1).unwrap_or("");
        let field = |key: &str| -> Option<String> {
            let start = json.find(&format!("\"{key}\":\""))? + key.len() + 4;
            let rest = json.get(start..)?;
            Some(rest.get(..rest.find('"')?)?.to_owned())
        };
        let center = field("center").ok_or("no centre")?;
        let width = field("width").ok_or("no width")?;
        for _ in 0..3 {
            let request = format!(
                "POST /preview HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-File: {second}\r\nX-Ocelli-Series-Window: {center} {width}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let reply = read_http(addr, request.as_bytes())?;
            if header_value(&reply, "X-Ocelli-Auto-Window").as_deref() != Some("series") {
                return Err(format!(
                    "the series preview was not labelled series: {reply}"
                ));
            }
        }
        if pools() - before != 1 {
            return Err(format!("three previews made {} pools", pools() - before));
        }
        Ok(())
    }

    /// `GET /held` as `(used, files, frames, inflight, free)`.
    fn held_figures(addr: std::net::SocketAddr) -> Result<[usize; 5], String> {
        let reply = read_http(
            addr,
            b"GET /held HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
        )?;
        let json = reply.split("\r\n\r\n").nth(1).unwrap_or("");
        let number = |key: &str| -> Result<usize, String> {
            let start = json
                .find(&format!("\"{key}\":"))
                .ok_or_else(|| format!("no {key} in {json}"))?
                + key.len()
                + 3;
            let rest = json.get(start..).unwrap_or("");
            let end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            rest.get(..end)
                .unwrap_or("")
                .parse::<usize>()
                .map_err(|_| format!("{key} is not a number in {json}"))
        };
        Ok([
            number("used")?,
            number("files")?,
            number("frames")?,
            number("inflight")?,
            number("free")?,
        ])
    }

    /// Review pass 18 S1 and S2. One `/series-window` round over held posted
    /// files of a series that stores no window, on a scheduled and on an
    /// unscheduled viewer. The round stores nothing and evicts nothing, so
    /// `used`, `files` and `frames` are what they were and `inflight` is 0
    /// after. With the budget full the decoded samples do not fit the free
    /// list and are freed by the decode job, so `free` is 0. With room to
    /// spare they are parked, and every sampled decode after the first takes
    /// the parked buffer of its length, so one 64 by 64 frame of 16-bit
    /// samples, 8,192 bytes, is parked after the round.
    #[test]
    fn a_series_window_round_leaves_the_cache_as_it_was() -> Result<(), String> {
        for scheduled in [true, false] {
            for full in [true, false] {
                let config = ViewerConfig {
                    cache_bytes: if full { 150 * 1024 } else { 8 * 1024 * 1024 },
                };
                let viewer = Arc::new(if scheduled {
                    Viewer::server(config)
                } else {
                    Viewer::new(config)
                });
                let listener =
                    TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
                let addr = listener.local_addr().map_err(|error| error.to_string())?;
                let serving = Arc::clone(&viewer);
                std::thread::spawn(move || {
                    let _ = serve_on(listener, serving);
                });
                let name = format!("scheduled {scheduled}, full {full}");
                let mut ids = Vec::new();
                for first in 0_u16..24 {
                    let file = grey_file_windowed(
                        64,
                        64,
                        |at| 1 + first + u16::try_from(at % 200).unwrap_or(0),
                        false,
                    )?;
                    let posted = post_bytes(addr, &file)?;
                    ids.push(header_value(&posted, "X-Ocelli-File").ok_or("no file id")?);
                }
                // Only the ids the process still holds, so the measured round
                // is one 200. A shorter list samples other images, so the
                // gone ones are dropped until a request names none.
                let ask = |ids: &[String]| {
                    let body: String = ids.iter().map(|id| format!("{id} 0\n")).collect();
                    read_http(
                        addr,
                        format!(
                            "POST /series-window HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        )
                        .as_bytes(),
                    )
                };
                for _ in 0..ids.len() {
                    let probe = ask(&ids)?;
                    if !status_is(&probe, 410) {
                        break;
                    }
                    let gone = probe.split("\r\n\r\n").nth(1).unwrap_or("").to_owned();
                    ids.retain(|id| !gone.contains(&format!("\"{id}\"")));
                }
                let before = held_figures(addr)?;
                let budget = if full { 150 * 1024 } else { 8 * 1024 * 1024 };
                let reply = ask(&ids)?;
                if !status_is(&reply, 200) {
                    return Err(format!("{name}: the round was not 200: {reply}"));
                }
                let after = held_figures(addr)?;
                if after[..3] != before[..3] || after[3] != 0 {
                    return Err(format!(
                        "{name}: used, files, frames, inflight went from {before:?} to {after:?}"
                    ));
                }
                let frame_bytes = 64 * 64 * 2;
                let fits = before[0] + frame_bytes <= budget;
                let parked = if fits { frame_bytes } else { 0 };
                if after[4] != parked {
                    return Err(format!(
                        "{name}: {} bytes parked, wanted {parked}",
                        after[4]
                    ));
                }
                if full == fits {
                    return Err(format!("{name}: the budget left room {fits}: {before:?}"));
                }
            }
        }
        Ok(())
    }

    /// A scheduled viewer on a free port, and its address.
    fn scheduled_viewer(cache_bytes: usize) -> Result<std::net::SocketAddr, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let viewer = Arc::new(Viewer::server(ViewerConfig { cache_bytes }));
        std::thread::spawn(move || {
            let _ = serve_on(listener, viewer);
        });
        Ok(addr)
    }

    /// Post `count` no-window files of `edge` square, stored values from
    /// `first`, and return their ids.
    fn post_series(
        addr: std::net::SocketAddr,
        count: u16,
        edge: u16,
        first: u16,
    ) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        for k in 0..count {
            let file = grey_file_windowed(
                edge,
                edge,
                |at| 1 + first + k + u16::try_from(at % 300).unwrap_or(0),
                false,
            )?;
            let posted = post_bytes(addr, &file)?;
            ids.push(header_value(&posted, "X-Ocelli-File").ok_or("no file id")?);
        }
        Ok(ids)
    }

    fn ask_series(addr: std::net::SocketAddr, ids: &[String]) -> Result<String, String> {
        let body: String = ids.iter().map(|id| format!("{id} 0\n")).collect();
        read_http(
            addr,
            format!(
                "POST /series-window HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .as_bytes(),
        )
    }

    /// Review pass 19 S1. Four series window rounds asked for at once on a
    /// scheduled viewer. Each answers 200, because a round beyond the limit
    /// waits rather than being refused, and exactly `SERIES_ROUNDS` run at
    /// once, so no more than that many pools of at most 4 MiB are reserved
    /// together and as many as may run do. Counted inside the round,
    /// whatever admitted it.
    #[test]
    fn at_most_p_series_window_rounds_run_at_once() -> Result<(), String> {
        let addr = scheduled_viewer(64 * 1024 * 1024)?;
        let mut lists = Vec::new();
        for series in 0_u16..4 {
            lists.push(post_series(addr, 16, 16, series * 7)?);
        }
        let generation = lists
            .first()
            .and_then(|ids| ids.first())
            .and_then(|id| FileId::parse(id))
            .ok_or("no id")?
            .generation;
        let held_rounds = crate::series_window::hold_rounds(generation);
        let start = Arc::new(std::sync::Barrier::new(lists.len()));
        let mut rounds = Vec::new();
        for ids in lists {
            let start = Arc::clone(&start);
            rounds.push(std::thread::spawn(move || {
                start.wait();
                ask_series(addr, &ids)
            }));
        }
        // All four requests must reach actual admission before release.
        // Releasing on just the first two entries would miss an oversized cap.
        let occupancy = held_rounds.wait_for_attempts(4);
        drop(held_rounds);
        for round in rounds {
            let reply = round
                .join()
                .map_err(|_| "a round thread panicked".to_owned())??;
            if !status_is(&reply, 200) {
                return Err(format!("a waiting round was not served: {reply}"));
            }
        }
        // Exactly `P`: more is the limit failing, fewer means rounds that
        // could have run together were held back.
        // F-216's P, the folder viewer's two decode permits, stated here
        // rather than read from the constant under test.
        let p = 2;
        let peak = crate::series_window::rounds_peak(generation);
        if peak != p {
            return Err(format!("{peak} rounds ran at once, the limit is {p}"));
        }
        let occupancy = occupancy.ok_or("four rounds did not reach admission")?;
        if occupancy != (2, 2) {
            return Err(format!(
                "round occupancy was {occupancy:?}, expected (2, 2)"
            ));
        }
        Ok(())
    }

    /// Review pass 20 S1. The fold unpacks into the permit's own scratch,
    /// which keeps the length of the last frame that permit read, and
    /// `unpack` refuses a destination of any other length. A 128 square
    /// series and then a 32 square series on one scheduled viewer: the
    /// smaller series must still pool every sampled image, 16 files of 1,024
    /// stored values from 1 up, none of them zero, so `counted` is 16,384.
    #[test]
    fn a_smaller_series_after_a_larger_one_pools_every_image() -> Result<(), String> {
        let addr = scheduled_viewer(64 * 1024 * 1024)?;
        let large = post_series(addr, 16, 128, 0)?;
        let first = ask_series(addr, &large)?;
        if !status_is(&first, 200) {
            return Err(format!("the 128 square series was not 200: {first}"));
        }
        let small = post_series(addr, 16, 32, 5)?;
        let reply = ask_series(addr, &small)?;
        let json = reply.split("\r\n\r\n").nth(1).unwrap_or("");
        if !status_is(&reply, 200) || !json.contains("\"skipped\":0,\"counted\":16384") {
            return Err(format!("the 32 square series after it was {reply}"));
        }
        Ok(())
    }

    /// Review pass 19 N2. The first round on a fresh scheduled viewer whose
    /// budget is its posted files' `used` plus less than one frame. A round
    /// whose buffer claim made room would evict a sampled file it has not
    /// read yet and answer 410. This one answers 200 and leaves `used`,
    /// `files` and `frames` as they were, with `inflight` 0.
    #[test]
    fn a_first_round_on_a_full_budget_evicts_nothing() -> Result<(), String> {
        let sizing = scheduled_viewer(64 * 1024 * 1024)?;
        post_series(sizing, 16, 64, 0)?;
        let used = held_figures(sizing)?[0];
        let addr = scheduled_viewer(used + 4096)?;
        let ids = post_series(addr, 16, 64, 0)?;
        let before = held_figures(addr)?;
        if before[1] != 16 {
            return Err(format!("a file was evicted at post: {before:?}"));
        }
        let reply = ask_series(addr, &ids)?;
        if !status_is(&reply, 200) {
            return Err(format!("the first round was not 200: {reply}"));
        }
        let after = held_figures(addr)?;
        if after[..3] != before[..3] || after[3] != 0 {
            return Err(format!(
                "the round moved the cache from {before:?} to {after:?}"
            ));
        }
        Ok(())
    }

    /// Review pass 18 S2. An id the cache no longer holds when its job is
    /// set up is gone, not skipped, so the round names it in its 410.
    #[test]
    fn a_fold_of_a_gone_id_is_gone() -> Result<(), String> {
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 1024 * 1024,
        });
        let gone = FileId {
            generation: 1,
            serial: 9,
        };
        let pool = AutoWindowPool::new(1).map_err(|_| "the pool was refused".to_owned())?;
        let (back, folded) = fold_for_window(&viewer, gone, 0, pool, None);
        if back.is_none() || folded != Folded::Gone {
            return Err(format!("a gone id folded as {folded:?}"));
        }
        Ok(())
    }

    /// A job that takes over a claim releases it on paths no request reaches:
    /// the file gone inside the job, and a decode that fails after a wait.
    #[test]
    fn a_job_releases_a_claim_it_cannot_use() -> Result<(), String> {
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 16 * 1024 * 1024,
        });
        let gate = viewer.grey_gate();
        let inflight = viewer.inflight_counter();
        let cache = viewer.cache_handle();
        let claim = gate.reserve(4096).ok_or("the room was not granted")?;
        let _gone = pooled_preview(
            PreviewSource::Gone,
            FrameRequest::default(),
            None,
            Some(claim),
            &inflight,
            &gate,
            &cache,
        );
        if gate.held().0 != 0 {
            return Err(format!("the gone job kept {}", gate.held().0));
        }
        let mut broken = grey_file(64, 64)?;
        broken.truncate(broken.len() - 100);
        let id = viewer
            .insert_file(broken)
            .ok_or("the broken file was not held")?;
        let found = viewer.preview_source(id, 0);
        if !matches!(found, PreviewSource::Shared(_)) {
            return Err("the broken file was not a decode".to_owned());
        }
        let claim = gate.reserve(4096).ok_or("the room was not granted")?;
        let outcome = pooled_preview(
            found,
            FrameRequest::default(),
            None,
            Some(claim),
            &inflight,
            &gate,
            &cache,
        );
        let PooledOutcome::Ready(work) = outcome else {
            return Err("the broken decode was deferred".to_owned());
        };
        if work.preview.is_ok() {
            return Err("the broken file decoded".to_owned());
        }
        if gate.held().0 != 0 {
            return Err(format!("the failed decode kept {}", gate.held().0));
        }
        Ok(())
    }

    /// A client that never reads holds a reply only until its deadline, even
    /// when each send moves a few bytes before it times out.
    #[test]
    fn a_reply_to_a_client_that_never_reads_ends_at_its_deadline() -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
        let addr = listener.local_addr().map_err(|error| error.to_string())?;
        let client = TcpStream::connect(addr).map_err(|error| error.to_string())?;
        let (mut server, _) = listener.accept().map_err(|error| error.to_string())?;
        let reply = bare(
            200,
            "application/octet-stream",
            vec![7_u8; 32 * 1024 * 1024],
        );
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let deadline = started + Duration::from_secs(2);
            let written = write_reply_by(&mut server, &reply, false, None, deadline);
            let _ = tx.send((written.is_err(), started.elapsed()));
        });
        // The guard: a write that ignores its deadline fails here, not by hanging.
        let (failed, took) = rx
            .recv_timeout(Duration::from_secs(15))
            .map_err(|_| "the write outlived its deadline by 13 s".to_owned())?;
        drop(client);
        if !failed {
            return Err("a 32 MiB reply to a client that never reads was written".to_owned());
        }
        if took > Duration::from_secs(4) {
            return Err(format!("the write ended {took:?} after it started"));
        }
        Ok(())
    }
    #[test]
    fn f245_dicweb_http_caps_before_body_read() -> Result<(), &'static str> {
        struct Case {
            label: &'static str,
            header: String,
            want: Want,
        }
        #[derive(Clone, Copy)]
        enum Want {
            P413Json,
            EndedEarly,
            NativeEndedEarly,
        }
        let qido_header = {
            let length = 2097153_usize;
            let mut header = String::new();
            header.push_str("POST /dicweb/qido HTTP/1.1\r\n");
            header.push_str("Host: 127.0.0.1\r\n");
            header.push_str("Content-Type: application/dicom+json\r\n");
            header.push_str("X-Qido-Level: study\r\n");
            header.push_str("X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n");
            header.push_str("X-Qido-Generation: 1\r\n");
            header.push_str(&format!("Content-Length: {length}\r\n"));
            header.push_str("Connection: close\r\n");
            header.push_str("\r\n");
            header
        };
        let wado_header = {
            let length = 33554433_usize;
            let mut header = String::new();
            header.push_str("POST /dicweb/instance HTTP/1.1\r\n");
            header.push_str("Host: 127.0.0.1\r\n");
            header.push_str(
                "Content-Type: multipart/related; type=\"application/dicom\"; boundary=\"f245-wado-boundary\"\r\n",
            );
            header.push_str("X-Wado-Study-Instance-UID: 2.25.1\r\n");
            header.push_str("X-Wado-Series-Instance-UID: 2.25.2\r\n");
            header.push_str("X-Wado-SOP-Instance-UID: 2.25.3\r\n");
            header.push_str("X-Wado-Source-Nonce: 00000000000000000000000000000000\r\n");
            header.push_str("X-Wado-Generation: 1\r\n");
            header.push_str(&format!("Content-Length: {length}\r\n"));
            header.push_str("Connection: close\r\n");
            header.push_str("\r\n");
            header
        };
        let legacy_header = {
            let length = 33554433_usize;
            let mut header = String::new();
            header.push_str("POST /file HTTP/1.1\r\n");
            header.push_str("Host: 127.0.0.1\r\n");
            header.push_str(&format!("Content-Length: {length}\r\n"));
            header.push_str("Connection: close\r\n");
            header.push_str("\r\n");
            header
        };
        let qido_exact_header = qido_header
            .clone()
            .replace("Content-Length: 2097153\r\n", "Content-Length: 2097152\r\n");
        let wado_exact_header = wado_header.clone().replace(
            "Content-Length: 33554433\r\n",
            "Content-Length: 33554432\r\n",
        );
        let qido_over_post_header = qido_header.clone().replace(
            "POST /dicweb/qido HTTP/1.1\r\n",
            "GET /dicweb/qido HTTP/1.1\r\n",
        );
        let cases = [
            Case {
                label: "qido above two MiB",
                header: qido_header,
                want: Want::P413Json,
            },
            Case {
                label: "wado above 32 MiB",
                header: wado_header,
                want: Want::P413Json,
            },
            Case {
                label: "qido exactly two MiB",
                header: qido_exact_header,
                want: Want::NativeEndedEarly,
            },
            Case {
                label: "wado exactly 32 MiB",
                header: wado_exact_header,
                want: Want::NativeEndedEarly,
            },
            Case {
                label: "qido above two MiB via GET",
                header: qido_over_post_header,
                want: Want::EndedEarly,
            },
            Case {
                label: "legacy file body read",
                header: legacy_header,
                want: Want::EndedEarly,
            },
        ];
        for case in &cases {
            let viewer = Viewer::new(ViewerConfig {
                cache_bytes: 8 * 1024 * 1024,
            });
            let listener = TcpListener::bind("127.0.0.1:0")
                .map_err(|_| "the loopback listener could not bind")?;
            let local = listener
                .local_addr()
                .map_err(|_| "the listener address was missing")?;
            let mut client =
                TcpStream::connect(local).map_err(|_| "the client could not connect")?;
            let mut server = listener
                .accept()
                .map_err(|_| "the server stream was not accepted")?
                .0;
            client
                .write_all(case.header.as_bytes())
                .map_err(|_| "the request header could not be written")?;
            drop(client);
            let mut pending = Vec::new();
            let stop = read_request(&mut server, &mut pending, 0, &viewer);
            drop(server);
            match (case.want, stop) {
                (Want::P413Json, Err(ReadStop::Reply(reply))) => {
                    if reply.status != 413 {
                        return Err("the refusal status was not 413");
                    }
                    if reply.content_type != "application/json" {
                        return Err("the refusal content type was not application/json");
                    }
                    if reply.error.is_some() {
                        return Err("the refusal carried an error label");
                    }
                    let parsed: serde_json::Value = serde_json::from_slice(&reply.body)
                        .map_err(|_| "the refusal body was not JSON")?;
                    if parsed != serde_json::json!({"code": "AllocationRefused"}) {
                        return Err("the refusal body was not the exact refusal JSON");
                    }
                }
                (Want::NativeEndedEarly, Err(ReadStop::Reply(reply))) => {
                    if reply.status != 400 {
                        return Err("the native ended-early status was not 400");
                    }
                    if reply.content_type != "application/json" {
                        return Err("the native ended-early content type was not application/json");
                    }
                    if reply.error.is_some() {
                        return Err("the native ended-early carried an error label");
                    }
                    let parsed: serde_json::Value = serde_json::from_slice(&reply.body)
                        .map_err(|_| "the native ended-early body was not JSON")?;
                    if parsed != serde_json::json!({"code": "InvalidRequest"}) {
                        return Err("the native ended-early body was not the exact refusal JSON");
                    }
                }
                (Want::NativeEndedEarly, Err(ReadStop::Io(_))) => {
                    return Err("the native ended-early read surfaced Io instead of the reply");
                }
                (Want::EndedEarly, Err(ReadStop::Reply(reply))) => {
                    if reply.status != 400 {
                        return Err("the ended-early status was not 400");
                    }
                    if reply.error != Some("length") {
                        return Err("the ended-early error label was not Some(\"length\")");
                    }
                    if reply.content_type != "text/plain; charset=utf-8" {
                        return Err(
                            "the ended-early content type was not text/plain; charset=utf-8",
                        );
                    }
                    if reply.body != b"the preview request ended early" {
                        return Err("the ended-early body was not the exact ended-early text");
                    }
                }
                (Want::EndedEarly, Err(ReadStop::Io(_))) => {
                    return Err(match case.label {
                        "qido exactly two MiB" => {
                            "the qido exact read surfaced Io instead of the ended-early reply"
                        }
                        "wado exactly 32 MiB" => {
                            "the wado exact read surfaced Io instead of the ended-early reply"
                        }
                        "qido above two MiB via GET" => {
                            "the qido GET read surfaced Io instead of the ended-early reply"
                        }
                        _ => "the legacy body read surfaced Io instead of the ended-early reply",
                    });
                }
                (Want::P413Json, Err(ReadStop::Io(_))) => {
                    return Err(match case.label {
                        "qido above two MiB" => "the qido refusal did not happen before body read",
                        "wado above 32 MiB" => "the wado refusal did not happen before body read",
                        _ => "the refusal did not happen before body read",
                    });
                }
                (_, Err(ReadStop::CleanClose)) => {
                    return Err("the read ended with a clean close instead of the wanted stop");
                }
                (_, Ok(_)) => {
                    return Err("the read unexpectedly succeeded instead of stopping");
                }
            }
        }
        Ok(())
    }
    #[test]
    fn qido_request_headers_parses_study_series_instance_metadata_successfully() {
        fn build_header(
            level: &str,
            parent_study: Option<&str>,
            parent_series: Option<&str>,
        ) -> String {
            let mut header = String::from(
                "POST /dicweb/qido HTTP/1.1\r\nContent-Type: application/dicom+json\r\n",
            );
            if let Some(study) = parent_study {
                header.push_str("X-Qido-Parent-Study: ");
                header.push_str(study);
                header.push_str("\r\n");
            }
            if let Some(series) = parent_series {
                header.push_str("X-Qido-Parent-Series: ");
                header.push_str(series);
                header.push_str("\r\n");
            }
            header.push_str("X-Qido-Level: ");
            header.push_str(level);
            header.push_str("\r\n");
            header.push_str("X-Qido-Source-Nonce: 00000000000000000000000000000000\r\n");
            header.push_str("X-Qido-Generation: 1\r\n");
            header.push_str("\r\n");
            header
        }

        let study_header = build_header("study", None, None);
        let study_parsed = parse_qido_request_headers(&study_header);
        assert_eq!(
            study_parsed,
            Ok(QidoRequestHeaders {
                scope: QidoScope::Study,
                source_nonce: String::from("00000000000000000000000000000000"),
                generation: 1,
            })
        );

        let series_header = build_header("series", Some("2.25.1"), None);
        let series_parsed = parse_qido_request_headers(&series_header);
        assert_eq!(
            series_parsed,
            Ok(QidoRequestHeaders {
                scope: QidoScope::Series {
                    study_uid: String::from("2.25.1"),
                },
                source_nonce: String::from("00000000000000000000000000000000"),
                generation: 1,
            })
        );

        let instance_header = build_header("instance", Some("2.25.1"), Some("2.25.2"));
        let instance_parsed = parse_qido_request_headers(&instance_header);
        assert_eq!(
            instance_parsed,
            Ok(QidoRequestHeaders {
                scope: QidoScope::Instance {
                    study_uid: String::from("2.25.1"),
                    series_uid: String::from("2.25.2"),
                },
                source_nonce: String::from("00000000000000000000000000000000"),
                generation: 1,
            })
        );
    }

    #[test]
    fn qido_request_headers_rejects_single_mutation_negative_cases() {
        fn baseline_header() -> String {
            String::from(
                "POST /dicweb/qido HTTP/1.1\r\nContent-Type: application/dicom+json\r\nX-Qido-Level: study\r\nX-Qido-Source-Nonce: 00000000000000000000000000000000\r\nX-Qido-Generation: 1\r\n\r\n",
            )
        }

        assert_eq!(
            parse_qido_request_headers(&baseline_header()),
            Ok(QidoRequestHeaders {
                scope: QidoScope::Study,
                source_nonce: String::from("00000000000000000000000000000000"),
                generation: 1,
            })
        );

        let missing_content_type =
            baseline_header().replace("Content-Type: application/dicom+json\r\n", "");
        assert_eq!(
            parse_qido_request_headers(&missing_content_type),
            Err(DicwebHeaderError::ContentType)
        );

        let duplicate_content_type = baseline_header().replace(
            "X-Qido-Level: study\r\n",
            "X-Qido-Level: study\r\nContent-Type: application/dicom+json\r\n",
        );
        assert_eq!(
            parse_qido_request_headers(&duplicate_content_type),
            Err(DicwebHeaderError::ContentType)
        );

        let wrong_media_type = baseline_header().replace(
            "Content-Type: application/dicom+json",
            "Content-Type: text/plain",
        );
        assert_eq!(
            parse_qido_request_headers(&wrong_media_type),
            Err(DicwebHeaderError::ContentType)
        );

        let missing_level = baseline_header().replace("X-Qido-Level: study\r\n", "");
        assert_eq!(
            parse_qido_request_headers(&missing_level),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let duplicate_level = baseline_header().replace(
            "X-Qido-Source-Nonce",
            "X-Qido-Level: study\r\nX-Qido-Source-Nonce",
        );
        assert_eq!(
            parse_qido_request_headers(&duplicate_level),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let uppercase_level =
            baseline_header().replace("X-Qido-Level: study", "X-Qido-Level: STUDY");
        assert_eq!(
            parse_qido_request_headers(&uppercase_level),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let unknown_level =
            baseline_header().replace("X-Qido-Level: study", "X-Qido-Level: patient");
        assert_eq!(
            parse_qido_request_headers(&unknown_level),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let parent_study_on_study_scope = baseline_header().replace(
            "X-Qido-Source-Nonce",
            "X-Qido-Parent-Study: 2.25.1\r\nX-Qido-Source-Nonce",
        );
        assert_eq!(
            parse_qido_request_headers(&parent_study_on_study_scope),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let nonce_uppercase_a = baseline_header().replace(
            "X-Qido-Source-Nonce: 00000000000000000000000000000000",
            "X-Qido-Source-Nonce: AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        );
        assert_eq!(
            parse_qido_request_headers(&nonce_uppercase_a),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let nonce_31_zeros = baseline_header().replace(
            "X-Qido-Source-Nonce: 00000000000000000000000000000000",
            "X-Qido-Source-Nonce: 0000000000000000000000000000000",
        );
        assert_eq!(
            parse_qido_request_headers(&nonce_31_zeros),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let generation_01 =
            baseline_header().replace("X-Qido-Generation: 1", "X-Qido-Generation: 01");
        assert_eq!(
            parse_qido_request_headers(&generation_01),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let generation_plus_one =
            baseline_header().replace("X-Qido-Generation: 1", "X-Qido-Generation: +1");
        assert_eq!(
            parse_qido_request_headers(&generation_plus_one),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let generation_above_max = baseline_header().replace(
            "X-Qido-Generation: 1",
            "X-Qido-Generation: 9007199254740992",
        );
        assert_eq!(
            parse_qido_request_headers(&generation_above_max),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let space_before_colon_level =
            baseline_header().replace("X-Qido-Level: study", "X-Qido-Level : study");
        assert_eq!(
            parse_qido_request_headers(&space_before_colon_level),
            Err(DicwebHeaderError::InvalidRequest)
        );

        let generation_max_canonical = baseline_header().replace(
            "X-Qido-Generation: 1",
            "X-Qido-Generation: 9007199254740991",
        );
        assert_eq!(
            parse_qido_request_headers(&generation_max_canonical),
            Ok(QidoRequestHeaders {
                scope: QidoScope::Study,
                source_nonce: String::from("00000000000000000000000000000000"),
                generation: 9007199254740991,
            })
        );
    }
    #[test]
    fn dicweb_instance_boundary_accepts_canonical_inputs() {
        let cases: &[(&str, &str)] = &[
            (
                "multipart/related; type=application/dicom; boundary=abc",
                "abc",
            ),
            (
                "multipart/related; type=\"application/dicom\"; boundary=\"abc\"",
                "abc",
            ),
            (
                "Multipart/Related; Type=Application/DICOM; Boundary=abc",
                "abc",
            ),
            (
                "multipart/related; type=application/dicom; transfer-syntax=*; boundary=abc",
                "abc",
            ),
            (
                "multipart/related; type=\"application/dicom\"; note=\"a;b\"; boundary=abc",
                "abc",
            ),
            (
                "multipart/related; type=application/dicom; boundary=\"a B_1.c\"",
                "a B_1.c",
            ),
            (
                "multipart/related; type=application/dicom; boundary=\"a\\(b\"",
                "a(b",
            ),
            (
                "multipart/related; type=application/dicom; boundary=\"a(b\"",
                "a(b",
            ),
        ];
        for (header, expected) in cases {
            assert_eq!(
                dicweb_instance_boundary(header),
                Ok(expected.to_string()),
                "boundary mismatch for header: {}",
                header
            );
        }
        let long_boundary = "a".repeat(70);
        let long_header = format!(
            "multipart/related; type=application/dicom; boundary={}",
            long_boundary
        );
        assert_eq!(
            dicweb_instance_boundary(&long_header),
            Ok(long_boundary.clone()),
            "70-character boundary must be accepted"
        );
    }

    #[test]
    fn dicweb_instance_boundary_rejects_faulty_inputs() {
        let wrong_base = "application/dicom; type=application/dicom; boundary=abc";
        assert_eq!(
            dicweb_instance_boundary(wrong_base),
            Err(DicwebHeaderError::ContentType),
            "wrong base type must be rejected"
        );
        let wrong_type = "multipart/related; type=application/pdf; boundary=abc";
        assert_eq!(
            dicweb_instance_boundary(wrong_type),
            Err(DicwebHeaderError::ContentType),
            "wrong type parameter must be rejected"
        );
        let missing_type = "multipart/related; boundary=abc";
        assert_eq!(
            dicweb_instance_boundary(missing_type),
            Err(DicwebHeaderError::ContentType),
            "missing type parameter must be rejected"
        );
        let missing_boundary = "multipart/related; type=application/dicom";
        assert_eq!(
            dicweb_instance_boundary(missing_boundary),
            Err(DicwebHeaderError::ContentType),
            "missing boundary parameter must be rejected"
        );
        let duplicate_boundary_lower =
            "multipart/related; type=application/dicom; boundary=abc; boundary=abc";
        assert_eq!(
            dicweb_instance_boundary(duplicate_boundary_lower),
            Err(DicwebHeaderError::ContentType),
            "duplicate boundary (lowercase) must be rejected"
        );
        let duplicate_boundary_mixed =
            "multipart/related; type=application/dicom; boundary=abc; BOUNDARY=abc";
        assert_eq!(
            dicweb_instance_boundary(duplicate_boundary_mixed),
            Err(DicwebHeaderError::ContentType),
            "duplicate boundary (mixed case) must be rejected"
        );
        let duplicate_type =
            "multipart/related; type=application/dicom; type=application/dicom; boundary=abc";
        assert_eq!(
            dicweb_instance_boundary(duplicate_type),
            Err(DicwebHeaderError::ContentType),
            "duplicate type parameter must be rejected"
        );
        let duplicate_unknown =
            "multipart/related; type=application/dicom; note=a; note=b; boundary=abc";
        assert_eq!(
            dicweb_instance_boundary(duplicate_unknown),
            Err(DicwebHeaderError::ContentType),
            "duplicate unknown parameter must be rejected"
        );
        let empty_boundary = "multipart/related; type=application/dicom; boundary= ";
        assert_eq!(
            dicweb_instance_boundary(empty_boundary),
            Err(DicwebHeaderError::ContentType),
            "empty boundary must be rejected"
        );
        let quoted_trailing_space = "multipart/related; type=application/dicom; boundary=\"abc \"";
        assert_eq!(
            dicweb_instance_boundary(quoted_trailing_space),
            Err(DicwebHeaderError::ContentType),
            "quoted trailing-space boundary must be rejected"
        );
        let tilde_boundary = "multipart/related; type=application/dicom; boundary=ab~c";
        assert_eq!(
            dicweb_instance_boundary(tilde_boundary),
            Err(DicwebHeaderError::ContentType),
            "illegal tilde boundary must be rejected"
        );
        let long_boundary = "a".repeat(71);
        let long_header = format!(
            "multipart/related; type=application/dicom; boundary={}",
            long_boundary
        );
        assert_eq!(
            dicweb_instance_boundary(&long_header),
            Err(DicwebHeaderError::ContentType),
            "71-character boundary must be rejected"
        );
        let unclosed_quote = "multipart/related; type=application/dicom; boundary=\"abc";
        assert_eq!(
            dicweb_instance_boundary(unclosed_quote),
            Err(DicwebHeaderError::ContentType),
            "unclosed quote must be rejected"
        );
        let dangling_escape = "multipart/related; type=application/dicom; boundary=\"abc\\";
        assert_eq!(
            dicweb_instance_boundary(dangling_escape),
            Err(DicwebHeaderError::ContentType),
            "dangling escape must be rejected"
        );
    }

    #[test]
    fn runtime_imports_handles_quote_forms_and_type_only() {
        let cases: Vec<(&str, Vec<String>)> = vec![
            (
                r#"export { bulkCreate, bulkDelete } from "./bulk.js";"#,
                vec!["bulk".to_string()],
            ),
            (
                r#"export { bulkCreate, bulkDelete } from './bulk.js';"#,
                vec!["bulk".to_string()],
            ),
            (
                "export {\n  bulkCreate,\n  bulkDelete,\n} from './bulk.js';",
                vec!["bulk".to_string()],
            ),
            (
                r#"import type { BulkOptions } from './bulk.js'; export type { BulkOptions };"#,
                vec![],
            ),
            (
                r#"import { applyOptions, resetOptions } from './options.js';"#,
                vec!["options".to_string()],
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(runtime_imports(input), expected);
        }
    }
}

#[cfg(test)]
mod refused_close_tests {
    //! F-318. A refusal decided from the headers is closed without a reset.
    //! Each test is deterministic on Linux loopback and fails without the
    //! half of `close_refused` it names.
    use super::*;

    /// A `/preview` header that `parse_header` refuses with a 400 before any
    /// body is read, declaring `length` body bytes.
    fn refused_preview(length: usize) -> String {
        format!(
            "POST /preview HTTP/1.1\r\nHost: 127.0.0.1\r\nX-Ocelli-Frame: not-a-number\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
        )
    }

    fn serve_one(
        viewer: Viewer,
    ) -> Result<(TcpStream, std::thread::JoinHandle<std::io::Result<()>>), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let address = listener.local_addr().map_err(|e| e.to_string())?;
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept()?;
            handle_connection_with(stream, &viewer)
        });
        let client = TcpStream::connect(address).map_err(|e| e.to_string())?;
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        client
            .set_write_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        Ok((client, server))
    }

    fn viewer(cap: usize) -> Viewer {
        Viewer::with_connection_cap(ViewerConfig { cache_bytes: 0 }, cap)
    }

    /// The headers and the whole body in one write, so the body is in the
    /// socket before the server reads and stays there past the reply. The
    /// client must read the whole reply and a clean end of stream.
    fn one_write_reads_the_reply(viewer: Viewer, body: usize) -> Result<Vec<u8>, String> {
        let (mut client, server) = serve_one(viewer)?;
        let mut request = refused_preview(body).into_bytes();
        request.resize(request.len() + body, 0xA5);
        client.write_all(&request).map_err(|e| e.to_string())?;
        let mut reply = Vec::new();
        client
            .read_to_end(&mut reply)
            .map_err(|e| format!("the refusal was reset: {e}"))?;
        server
            .join()
            .map_err(|_| "the server thread panicked".to_owned())?
            .map_err(|e| e.to_string())?;
        Ok(reply)
    }

    #[test]
    fn a_header_refusal_with_its_body_unread_reaches_the_client_whole() -> Result<(), String> {
        // Dropping a socket with unread input can reset the client before
        // it observes EOF on the refusal. Cover both the complete drain
        // and the capped drain with unread bytes left to discard.
        for body in [20_000, BUSY_DRAIN_CAP * 3] {
            let reply = one_write_reads_the_reply(viewer(32), body)
                .map_err(|error| format!("{body}-byte body: {error}"))?;
            let text = String::from_utf8_lossy(&reply);
            assert!(text.starts_with("HTTP/1.1 400 "), "{body}: {text}");
            assert!(text.contains("Connection: close"), "{body}: {text}");
        }
        Ok(())
    }

    #[test]
    fn a_header_refusal_lets_a_slow_client_finish_its_body() -> Result<(), String> {
        // Without the drain the server closes as soon as the reply is out, so
        // the first late write is answered with a reset and the second fails.
        let (mut client, server) = serve_one(viewer(32))?;
        client
            .write_all(refused_preview(20_000).as_bytes())
            .map_err(|e| e.to_string())?;
        let mut reply = Vec::new();
        client
            .read_to_end(&mut reply)
            .map_err(|e| format!("the refusal was reset: {e}"))?;
        let text = String::from_utf8_lossy(&reply);
        assert!(text.starts_with("HTTP/1.1 400 "), "{text}");
        let half = [0xA5_u8; 10_000];
        for which in ["first", "second"] {
            std::thread::sleep(Duration::from_millis(30));
            client
                .write_all(&half)
                .map_err(|e| format!("the {which} late write failed: {e}"))?;
        }
        server
            .join()
            .map_err(|_| "the server thread panicked".to_owned())?
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    #[test]
    fn a_busy_503_with_a_body_over_the_drain_cap_reaches_the_client_whole() -> Result<(), String> {
        // A cap of zero answers every connection busy. The body is over
        // BUSY_DRAIN_CAP, so the drain alone leaves bytes unread at close and
        // only the write half shut first keeps the reply readable.
        let body = BUSY_DRAIN_CAP * 3;
        let reply = one_write_reads_the_reply(viewer(0), body)?;
        let text = String::from_utf8_lossy(&reply);
        assert!(text.starts_with("HTTP/1.1 503 "), "{text}");
        assert!(text.contains("X-Ocelli-Error: busy"), "{text}");
        Ok(())
    }
}

#[cfg(test)]
// Permanent regression adapted from independent Codex reviewer f244_review.
mod f239_palette_admission {
    use super::*;
    #[test]
    fn palette_admission_preserves_a_read_held_frame() -> Result<(), String> {
        let mut a = crate::colour::palette_admission_fixture(true)?;
        a.shrink_to_fit();
        let mut b = a.clone();
        b.shrink_to_fit();
        let probe = Viewer::new(crate::ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        });
        let probeid = probe.insert_file(a.clone()).ok_or("probe post refused")?;
        let (first, _) = preview_held(
            &probe,
            probeid,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        assert_eq!(first.status, 200);
        let frame = probe.pressure().used;
        let budget = frame
            .saturating_mul(2)
            .saturating_add(b.capacity())
            .saturating_sub(1);
        let viewer = Viewer::new(crate::ViewerConfig {
            cache_bytes: budget,
        });
        let aid = viewer.insert_file(a).ok_or("A post refused")?;
        assert_eq!(
            preview_held(
                &viewer,
                aid,
                FrameRequest::default(),
                &DisplayHeaders::default(),
                None
            )
            .0
            .status,
            200
        );
        let reading = match viewer.preview_source(aid, 0) {
            PreviewSource::Hit(held) => held,
            _ => return Err("A not held".to_owned()),
        };
        let bid = viewer.insert_file(b).ok_or("B post refused")?;
        let (second, _) = preview_held(
            &viewer,
            bid,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        assert_eq!(second.status, 200);
        let (again, _) = preview_held(
            &viewer,
            aid,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        assert_eq!(
            (again.status, again.source),
            (200, Some("held")),
            "active A was lost when a palette B was admitted"
        );
        drop(reading);
        Ok(())
    }
    #[test]
    fn missing_palette_keeps_its_refusal_and_independent_calibrated_length() -> Result<(), String> {
        // Independent review's public missing-palette regression: valid
        // unsigned samples and 1 mm spacing still support a length. Palette
        // drawing refuses by name, without making geometry unavailable.
        let bytes = crate::colour::palette_admission_fixture(false)?;
        let points = [ImagePoint { x: 0.5, y: 0.5 }, ImagePoint { x: 1.5, y: 0.5 }];
        let json = crate::measure_frame(&bytes, 0, MeasureShape::Length, &points)
            .map_err(|error| error.to_string())?;
        assert!(
            json.contains("\"length\":{\"value\":1,\"unit\":\"mm\""),
            "{json}"
        );
        let viewer = Viewer::new(ViewerConfig {
            cache_bytes: 64 * 1024,
        });
        let id = viewer
            .insert_file(bytes)
            .ok_or("missing-palette file was not held")?;
        let (first, _) = preview_held(
            &viewer,
            id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        assert_eq!(
            (first.status, first.error),
            (400, Some("colour-unavailable"))
        );
        let after = decode_ticks();
        let held = match viewer.preview_source(id, 0) {
            PreviewSource::Hit(held) => held,
            _ => return Err("refused colour recipe was not cached".to_owned()),
        };
        assert!(held.recipe.is_err());
        let result = measure_json_with_scratch(
            &held,
            0,
            MeasureShape::Length,
            &points,
            &mut crate::colour::ColourScratch::default(),
            None,
        )
        .map_err(|error| error.to_string())?;
        assert_eq!(result, json);
        let (again, _) = preview_held(
            &viewer,
            id,
            FrameRequest::default(),
            &DisplayHeaders::default(),
            None,
        );
        assert_eq!(
            (again.status, again.error),
            (400, Some("colour-unavailable"))
        );
        assert_eq!(
            decode_ticks(),
            after,
            "repeated palette refusal must reuse its held preparation"
        );
        Ok(())
    }
}

#[cfg(test)]
mod video_source_consumer_tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn prepared_video_misses_name_upload_requirement_on_existing_native_consumers()
    -> Result<(), String> {
        let viewer = Arc::new(Viewer::new(crate::ViewerConfig {
            cache_bytes: 1024 * 1024,
        }));
        let page = PageToken::parse("00000000000000000000000000000001").ok_or("page")?;
        let mp4 = include_bytes!(
            "../../../crates/ocelli-codec/tests/fixtures/video/identity/identity.mp4"
        );
        let file =
            crate::video_source::synthetic_video_instance(mp4, "1.2.840.10008.1.2.4.102", 60)?;
        let id = viewer
            .insert_posted(file, None, None, Some(page))
            .ok_or("file")?;
        let source = viewer
            .with_workspace(|_| viewer.prepare_video_source(id, page))
            .map_err(|e| format!("{e:?}"))?;
        for (path, headers, body) in [
            ("/preview", "", ""),
            ("/value", "X-Ocelli-Points: 0.5,0.5\r\n", ""),
            ("/measure", "X-Ocelli-Shape: rectangle\r\n", "0,0 1,1"),
            ("/region", "X-Ocelli-Region: 0,0,1,1\r\n", ""),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
            let address = listener.local_addr().map_err(|e| e.to_string())?;
            let server_viewer = Arc::clone(&viewer);
            let server = std::thread::spawn(move || -> Result<u64, String> {
                let (stream, _) = listener.accept().map_err(|e| e.to_string())?;
                let before = decode_ticks();
                handle_connection_with(stream, &server_viewer).map_err(|e| e.to_string())?;
                Ok(decode_ticks().saturating_sub(before))
            });
            let mut client = TcpStream::connect(address).map_err(|e| e.to_string())?;
            client
                .set_read_timeout(Some(Duration::from_secs(5)))
                .map_err(|e| e.to_string())?;
            let request = format!(
                "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nX-Ocelli-File: {}\r\n{headers}Content-Length: {}\r\n\r\n{body}",
                id.header_value(),
                body.len()
            );
            client
                .write_all(request.as_bytes())
                .map_err(|e| e.to_string())?;
            let mut reply = String::new();
            client
                .read_to_string(&mut reply)
                .map_err(|e| e.to_string())?;
            let decodes = server.join().map_err(|_| "server panic")??;
            assert_eq!(decodes, 0, "{path} entered the native image decoder");
            assert!(reply.starts_with("HTTP/1.1 409"), "{path}: {reply}");
            assert!(reply.contains("video-frame-required"), "{path}: {reply}");
        }
        drop(source);
        assert_eq!(viewer.memory_census().inflight, 0);
        Ok(())
    }
}

#[cfg(test)]
mod video_http_tests {
    use super::*;
    use crate::held::{UploadStage, VideoWant};
    use crate::video_source::{ordered_video_instance, synthetic_video_instance};
    const PAGE_TOKEN: &str = "00000000000000000000000000000001";
    const MP4: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/identity/identity.mp4");
    const TEN: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/hevc_main10.mp4");
    const MPEG2_MP_ML: &str = "1.2.840.10008.1.2.4.100";
    /// F-241's twelve frame, 64 by 64 MPEG-2 clip, F-242's playback fixture.
    const MPEG2_GOP4: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.m2v");
    /// The same clip in an MP4 sample entry, whose `colr` box carries
    /// matrix 6.
    const MPEG2_MP4: &[u8] =
        include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.mp4");
    const MPEG2_CONTAINERS: [(&str, &[u8]); 5] = [
        ("Mpeg2Es", MPEG2_GOP4),
        ("Mp4", MPEG2_MP4),
        (
            "MpegTs",
            include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.m2t"),
        ),
        (
            "ProgramStream",
            include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.mpg"),
        ),
        (
            "BarePes",
            include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/mpeg2_gop4.pes"),
        ),
    ];

    struct Fixture {
        viewer: Arc<Viewer>,
        file: FileId,
        page: PageToken,
    }
    fn fixture(bits: u16, budget: usize, scheduled: bool) -> Result<Fixture, String> {
        let config = ViewerConfig {
            cache_bytes: budget,
        };
        let viewer = Arc::new(if scheduled {
            Viewer::server(config)
        } else {
            Viewer::new(config)
        });
        let page = PageToken::parse(PAGE_TOKEN).ok_or("page")?;
        let mut bytes = synthetic_video_instance(
            if bits == 10 { TEN } else { MP4 },
            if bits == 10 {
                "1.2.840.10008.1.2.4.107"
            } else {
                "1.2.840.10008.1.2.4.102"
            },
            2,
        )?;
        if bits == 10 {
            for (element, value) in [(0x00_u8, 16_u16), (0x01, 10), (0x02, 9)] {
                let pattern = [0x28, 0, element, 1, b'U', b'S', 2, 0];
                let offset = bytes
                    .windows(8)
                    .position(|row| row == pattern)
                    .ok_or("depth field")?
                    + 8;
                bytes
                    .get_mut(offset..offset + 2)
                    .ok_or("depth range")?
                    .copy_from_slice(&value.to_le_bytes());
            }
        }
        let file = viewer
            .insert_posted(bytes, None, None, Some(page))
            .ok_or("post")?;
        Ok(Fixture { viewer, file, page })
    }
    struct Session {
        client: TcpStream,
        server: std::thread::JoinHandle<Result<u64, String>>,
    }
    fn session(viewer: &Arc<Viewer>) -> Result<Session, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let address = listener.local_addr().map_err(|e| e.to_string())?;
        let viewer = Arc::clone(viewer);
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().map_err(|e| e.to_string())?;
            let before = decode_ticks();
            handle_connection_with(stream, &viewer).map_err(|e| e.to_string())?;
            Ok(decode_ticks().saturating_sub(before))
        });
        let client = TcpStream::connect(address).map_err(|e| e.to_string())?;
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|e| e.to_string())?;
        Ok(Session { client, server })
    }
    fn finish(session: Session) -> Result<Vec<u8>, String> {
        finish_with_decodes(session, 0)
    }
    fn finish_with_decodes(mut session: Session, expected: u64) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut scratch = [0; 8192];
        loop {
            match session.client.read(&mut scratch) {
                Ok(0) => break,
                Ok(count) => bytes.extend_from_slice(scratch.get(..count).ok_or("read range")?),
                Err(error)
                    if error.kind() == std::io::ErrorKind::ConnectionReset && !bytes.is_empty() =>
                {
                    break;
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        assert_eq!(
            session.server.join().map_err(|_| "server panic")??,
            expected,
            "connection-thread native image decoder count differs"
        );
        Ok(bytes)
    }
    fn headers(f: &Fixture, path: &str, length: usize, extra: &str) -> String {
        format!(
            "POST {path} HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: {length}\r\nX-Ocelli-File: {}\r\nX-Ocelli-Page: {}\r\n{extra}\r\n",
            f.file.header_value(),
            f.page.header_value()
        )
    }
    fn ask(f: &Fixture, path: &str, extra: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let mut session = session(&f.viewer)?;
        session
            .client
            .write_all(headers(f, path, body.len(), extra).as_bytes())
            .map_err(|e| e.to_string())?;
        session.client.write_all(body).map_err(|e| e.to_string())?;
        finish(session)
    }
    fn status(reply: &[u8]) -> Result<u16, String> {
        std::str::from_utf8(
            reply
                .get(
                    ..reply
                        .iter()
                        .position(|b| *b == b'\n')
                        .ok_or("status line")?,
                )
                .ok_or("status bytes")?,
        )
        .map_err(|e| e.to_string())?
        .split_whitespace()
        .nth(1)
        .ok_or("status")?
        .parse()
        .map_err(|_| "status number".into())
    }
    fn body(reply: &[u8]) -> Result<&[u8], String> {
        let end = reply
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .ok_or("response header")?
            + 4;
        reply.get(end..).ok_or("response body".into())
    }
    fn tuple(f: &Fixture, slot: u32, issue: u64) -> VideoWant {
        VideoWant {
            page: f.page,
            file: f.file,
            slot,
            issue,
            sample: 2,
            epoch: 7,
        }
    }
    fn tuple_headers(want: VideoWant) -> String {
        format!(
            "X-Ocelli-Video-Slot: {}\r\nX-Ocelli-Video-Issue: {}\r\nX-Ocelli-Frame: {}\r\nX-Ocelli-Video-Epoch: {}\r\n",
            want.slot, want.issue, want.sample, want.epoch
        )
    }
    fn prepare(f: &Fixture) -> Result<(), String> {
        let reply = ask(f, "/video-source", "", &[])?;
        if status(&reply)? != 200 {
            return Err(String::from_utf8_lossy(&reply).into_owned());
        }
        Ok(())
    }
    fn reserve(f: &Fixture, want: VideoWant) -> Result<(), String> {
        let reply = ask(f, "/video-want", &tuple_headers(want), &[])?;
        assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
        Ok(())
    }
    fn planes(f: &Fixture, want: VideoWant, format: u32) -> Result<Vec<u8>, String> {
        let source = f
            .viewer
            .prepare_video_source(f.file, f.page)
            .map_err(|e| format!("{e:?}"))?;
        let visible = source.table().codec_config().visible_size;
        let pixels = visible.width as usize * visible.height as usize;
        let payload = pixels * 3 / if format == 3 { 1 } else { 2 };
        let mut bytes = vec![0_u8; 48 + payload];
        for (offset, value) in [
            (0, 0x3146564f),
            (4, 1),
            (16, want.slot),
            (20, want.sample),
            (24, format),
            (28, visible.width),
            (32, visible.height),
            (36, u32::try_from(payload).map_err(|_| "payload length")?),
            (40, want.epoch),
        ] {
            bytes
                .get_mut(offset..offset + 4)
                .ok_or("envelope field")?
                .copy_from_slice(&value.to_le_bytes());
        }
        bytes
            .get_mut(8..16)
            .ok_or("issue")?
            .copy_from_slice(&want.issue.to_le_bytes());
        // Y=235, Cb=128, Cr=255 produces an unclipped red component above255.
        // The ten-bit copy uses Y940/Cb512/Cr1020 in explicit little endian.
        let data = bytes.get_mut(48..).ok_or("planes")?;
        if format == 3 {
            for (index, pair) in data.chunks_exact_mut(2).enumerate() {
                let value: u16 = if index < pixels {
                    940
                } else if index < pixels + pixels / 4 {
                    512
                } else {
                    1020
                };
                pair.copy_from_slice(&value.to_le_bytes());
            }
        } else {
            for (index, byte) in data.iter_mut().enumerate() {
                *byte = if index < pixels {
                    235
                } else if format == 2 {
                    if (index - pixels).is_multiple_of(2) {
                        128
                    } else {
                        255
                    }
                } else if index < pixels + pixels / 4 {
                    128
                } else {
                    255
                };
            }
        }
        Ok(bytes)
    }
    fn upload(f: &Fixture, want: VideoWant, bytes: &[u8]) -> Result<Vec<u8>, String> {
        ask(
            f,
            "/video-frame",
            &format!(
                "Content-Type: application/octet-stream\r\n{}",
                tuple_headers(want)
            ),
            bytes,
        )
    }

    #[test]
    fn native_source_stream_want_release_and_exact_ack_compose_with_existing_consumers()
    -> Result<(), String> {
        for scheduled in [false, true] {
            let f = fixture(8, 1024 * 1024, scheduled)?;
            let source = ask(&f, "/video-source", "", &[])?;
            assert_eq!(status(&source)?, 200);
            let facts: serde_json::Value =
                serde_json::from_slice(body(&source)?).map_err(|e| e.to_string())?;
            assert!(
                facts
                    .pointer("/samples")
                    .and_then(serde_json::Value::as_u64)
                    .ok_or("samples")?
                    > 2
            );
            assert_eq!(
                facts.pointer("/diagnostics/frameCountDisagrees"),
                Some(&serde_json::Value::Bool(true))
            );
            let stream = ask(&f, "/video-stream", "", &[])?;
            assert_eq!(body(&stream)?, MP4);
            assert!(
                String::from_utf8_lossy(&stream)
                    .contains("X-Ocelli-Video-Uid: 1.2.840.10008.1.2.4.102")
            );
            assert!(String::from_utf8_lossy(&stream).contains("X-Ocelli-Video-Bits-Stored: 8"));
            let wanted = tuple(&f, 0, (1_u64 << 40) + 41);
            reserve(&f, wanted)?;
            let wire = planes(&f, wanted, 1)?;
            let reply = upload(&f, wanted, &wire)?;
            assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
            let ack: serde_json::Value =
                serde_json::from_slice(body(&reply)?).map_err(|e| e.to_string())?;
            assert_eq!(ack, video_upload::tuple(wanted));
            assert!(body(&reply)?.len() < 512);
            let retry = ask(&f, "/video-want", &tuple_headers(wanted), &[])?;
            let retry: serde_json::Value =
                serde_json::from_slice(body(&retry)?).map_err(|e| e.to_string())?;
            assert_eq!(retry.pointer("/hit"), Some(&serde_json::Value::Bool(true)));
            let frame_header = "X-Ocelli-Frame: 2\r\n";
            let preview = ask(&f, "/preview", frame_header, &[])?;
            assert_eq!(
                status(&preview)?,
                200,
                "{}",
                String::from_utf8_lossy(&preview)
            );
            assert_eq!(body(&preview)?.first(), Some(&255));
            let raw = ask(
                &f,
                "/value",
                &format!("{frame_header}X-Ocelli-Points: 0.5,0.5\r\n"),
                &[],
            )?;
            assert_eq!(status(&raw)?, 200);
            let text = String::from_utf8_lossy(body(&raw)?);
            assert!(text.contains("rgb"), "{text}");
            let raw_json: serde_json::Value =
                serde_json::from_slice(body(&raw)?).map_err(|e| e.to_string())?;
            let red = raw_json
                .pointer("/points/0/rgb/0")
                .and_then(serde_json::Value::as_f64)
                .ok_or("raw red")?;
            assert!(red > 255.0, "raw RGB was clipped: {text}");
            let region = ask(
                &f,
                "/region",
                &format!("{frame_header}X-Ocelli-Region: 0,0,1,1\r\n"),
                &[],
            )?;
            // F-279's operator decision of 2026-11-14 windows a colour
            // region through luminance rather than refusing it, and its
            // `POST /region` row answers `{"min":..,"max":..,"count":..}`
            // with luminance extremes for colour. Every converted pixel of
            // this frame is the same colour, so the extremes agree.
            assert_eq!(
                status(&region)?,
                200,
                "{}",
                String::from_utf8_lossy(&region)
            );
            let extent: serde_json::Value =
                serde_json::from_slice(body(&region)?).map_err(|e| e.to_string())?;
            let least = extent
                .pointer("/min")
                .and_then(serde_json::Value::as_f64)
                .ok_or("region min")?;
            let greatest = extent
                .pointer("/max")
                .and_then(serde_json::Value::as_f64)
                .ok_or("region max")?;
            let count = extent
                .pointer("/count")
                .and_then(serde_json::Value::as_u64)
                .ok_or("region count")?;
            // One pixel centre lies in the 0,0,1,1 rectangle. Y 235, Cb 128
            // and Cr 255 invert through PS3.3 C.7.6.3.1.2's partial range
            // matrix, solved exactly, to R 457.699, G 151.754 and B 254.990,
            // unclipped as F-241 AC14 keeps converted video, and F-279's Rec.
            // 709 weights 0.2126, 0.7152 and 0.0722 give 224.2517865709613.
            // The reply carries f32 extremes, so the bound is one f32 ulp at
            // 224, 2 to the power -16. Clipped RGB answers near 181.16 and
            // Rec. 601 weights near 255.0, and both are red.
            let luminance = 224.251_786_570_961_3_f64;
            let ulp = 1.0 / 65_536.0;
            assert_eq!(count, 1, "the colour region's pixel count: {extent}");
            assert!(
                (least - luminance).abs() <= ulp && (greatest - luminance).abs() <= ulp,
                "a uniform colour frame's luminance extremes: {extent}"
            );
            let unavailable = ask(
                &f,
                "/measure",
                &format!("{frame_header}X-Ocelli-Shape: rectangle\r\n"),
                b"0,0 2,2",
            )?;
            assert_eq!(
                status(&unavailable)?,
                400,
                "out-of-declaration calibration was fabricated"
            );
            let first = VideoWant {
                sample: 0,
                issue: wanted.issue + 1,
                ..wanted
            };
            reserve(&f, first)?;
            assert_eq!(status(&upload(&f, first, &planes(&f, first, 1)?)?)?, 200);
            let measured = ask(
                &f,
                "/measure",
                "X-Ocelli-Frame: 0\r\nX-Ocelli-Shape: rectangle\r\n",
                b"0,0 2,2",
            )?;
            assert_eq!(
                status(&measured)?,
                200,
                "{}",
                String::from_utf8_lossy(&measured)
            );
            let measured: serde_json::Value =
                serde_json::from_slice(body(&measured)?).map_err(|e| e.to_string())?;
            assert!(
                measured
                    .pointer("/stats/channels/r/mean")
                    .and_then(serde_json::Value::as_f64)
                    .ok_or_else(|| format!("missing ROI red: {measured}"))?
                    > 255.0
            );
            let released = ask(
                &f,
                "/video-release",
                &format!(
                    "X-Ocelli-Video-Slot: 0\r\nX-Ocelli-Video-Issue: {}\r\n",
                    wanted.issue + 2
                ),
                &[],
            )?;
            assert_eq!(status(&released)?, 200);
            assert_eq!(status(&upload(&f, wanted, &wire)?)?, 409);
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    #[test]
    fn all_three_tight_formats_and_little_endian_ten_bit_are_real_native_uploads()
    -> Result<(), String> {
        for (bits, format) in [(8, 1), (8, 2), (10, 3)] {
            let f = fixture(bits, 1024 * 1024, false)?;
            prepare(&f)?;
            let wanted = tuple(&f, 8, 1);
            reserve(&f, wanted)?;
            let reply = upload(&f, wanted, &planes(&f, wanted, format)?)?;
            assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
            let raw = ask(
                &f,
                "/value",
                "X-Ocelli-Frame: 2\r\nX-Ocelli-Points: 0.5,0.5\r\n",
                &[],
            )?;
            assert_eq!(status(&raw)?, 200);
            let raw: serde_json::Value =
                serde_json::from_slice(body(&raw)?).map_err(|e| e.to_string())?;
            for (path, expected) in [
                ("/points/0/rgb/0", 458.0_f64),
                ("/points/0/rgb/1", 152.0),
                ("/points/0/rgb/2", 255.0),
            ] {
                assert_eq!(
                    raw.pointer(path)
                        .and_then(serde_json::Value::as_f64)
                        .ok_or("RGB channel")?
                        .round()
                        .to_bits(),
                    expected.to_bits()
                );
            }
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    #[test]
    fn header_only_refusals_precede_body_or_conversion_and_never_advance_a_want()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let regular = format!(
            "Content-Type: application/octet-stream\r\n{}",
            tuple_headers(wanted)
        );
        for (length, extra, expected) in [
            (video_upload::BODY_CAP + 1, regular.clone(), 413),
            (
                48,
                regular.replace("X-Ocelli-Video-Issue: 1", "X-Ocelli-Video-Issue: 2"),
                409,
            ),
            (48, format!("{regular}X-Ocelli-Video-Issue: 1\r\n"), 400),
            (
                48,
                regular.replace("X-Ocelli-Video-Issue: 1", "X-Ocelli-Video-Issue: 01"),
                400,
            ),
            (
                48,
                regular.replace("X-Ocelli-Video-Epoch: 7", "X-Ocelli-Video-Epoch: 0"),
                400,
            ),
            (48, format!("{regular}Content-Length: 48\r\n"), 400),
            (48, regular.replace("X-Ocelli-Frame: 2\r\n", ""), 400),
            (48, format!("{regular}Transfer-Encoding: chunked\r\n"), 400),
        ] {
            let mut session = session(&f.viewer)?;
            session
                .client
                .write_all(headers(&f, "/video-frame", length, &extra).as_bytes())
                .map_err(|e| e.to_string())?;
            assert_eq!(status(&finish(session)?)?, expected);
            assert_eq!(f.viewer.memory_census().frames, 0);
            assert_eq!(f.viewer.memory_census().inflight, 0);
            assert!(
                !f.viewer
                    .inflight_steps()
                    .iter()
                    .any(|step| step.label == "video-payload" || step.label == "video-converted"),
                "header-only refusal allocated or converted plane owners"
            );
        }
        let gone = Fixture {
            viewer: Arc::clone(&f.viewer),
            file: FileId {
                generation: f.file.generation,
                serial: u64::MAX,
            },
            page: f.page,
        };
        let mut session = session(&f.viewer)?;
        session
            .client
            .write_all(headers(&gone, "/video-frame", 48, &regular).as_bytes())
            .map_err(|e| e.to_string())?;
        assert_eq!(status(&finish(session)?)?, 410);
        Ok(())
    }

    #[test]
    fn invalid_fixed_header_refuses_while_payload_is_held_without_payload_allocation()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let valid = planes(&f, wanted, 1)?;
        for (offset, value) in [
            (0, 0),
            (4, 2),
            (16, 1),
            (20, 1),
            (24, 4),
            (28, 0),
            (28, 3),
            (28, 2),
            (32, 0),
            (36, 1),
            (40, 8),
            (44, 1),
        ] {
            let mut fixed = valid.get(..48).ok_or("fixed")?.to_vec();
            fixed
                .get_mut(offset..offset + 4)
                .ok_or("mutant")?
                .copy_from_slice(&u32::to_le_bytes(value));
            let mut session = session(&f.viewer)?;
            session
                .client
                .write_all(
                    headers(
                        &f,
                        "/video-frame",
                        valid.len(),
                        &format!(
                            "Content-Type: application/octet-stream\r\n{}",
                            tuple_headers(wanted)
                        ),
                    )
                    .as_bytes(),
                )
                .map_err(|e| e.to_string())?;
            session
                .client
                .write_all(&fixed)
                .map_err(|e| e.to_string())?;
            assert_eq!(status(&finish(session)?)?, 400);
            assert_eq!(f.viewer.memory_census().frames, 0);
            assert_eq!(f.viewer.memory_census().inflight, 0);
            assert!(
                !f.viewer
                    .inflight_steps()
                    .iter()
                    .any(|step| step.label == "video-payload" || step.label == "video-converted"),
                "invalid fixed envelope allocated or converted payload"
            );
        }
        let wrong_depth = planes(&f, wanted, 3)?;
        let reply = upload(&f, wanted, &wrong_depth)?;
        assert_eq!(status(&reply)?, 400);
        let mut trailing = valid.clone();
        trailing.push(0);
        assert_eq!(status(&upload(&f, wanted, &trailing)?)?, 400);
        Ok(())
    }

    #[test]
    fn actual_body_and_converted_frame_late_races_cannot_resurrect_or_replace_newer_authority()
    -> Result<(), String> {
        for stage in [UploadStage::Body, UploadStage::Converted] {
            for operation in [
                "supersede",
                "switch",
                "epoch",
                "release",
                "forget",
                "page",
                "evict",
            ] {
                let f = fixture(8, 1024 * 1024, true)?;
                prepare(&f)?;
                let wanted = tuple(&f, 0, 1);
                reserve(&f, wanted)?;
                let other = VideoWant { slot: 1, ..wanted };
                reserve(&f, other)?;
                let wire = planes(&f, wanted, 1)?;
                let (reached, resume) = f.viewer.hold_video_upload(stage);
                let mut session = session(&f.viewer)?;
                session
                    .client
                    .write_all(
                        headers(
                            &f,
                            "/video-frame",
                            wire.len(),
                            &format!(
                                "Content-Type: application/octet-stream\r\n{}",
                                tuple_headers(wanted)
                            ),
                        )
                        .as_bytes(),
                    )
                    .map_err(|e| e.to_string())?;
                session.client.write_all(&wire).map_err(|e| e.to_string())?;
                reached.wait();
                assert!(f.viewer.memory_census().inflight > 0);
                match operation {
                    "supersede" => reserve(
                        &f,
                        VideoWant {
                            issue: 2,
                            sample: 3,
                            ..wanted
                        },
                    )?,
                    "switch" => {
                        let file = f
                            .viewer
                            .insert_posted(
                                synthetic_video_instance(MP4, "1.2.840.10008.1.2.4.102", 2)?,
                                None,
                                None,
                                Some(f.page),
                            )
                            .ok_or("replacement")?;
                        let replacement = Fixture {
                            viewer: Arc::clone(&f.viewer),
                            file,
                            page: f.page,
                        };
                        prepare(&replacement)?;
                        reserve(
                            &replacement,
                            VideoWant {
                                file,
                                issue: 2,
                                ..wanted
                            },
                        )?;
                    }
                    "epoch" => reserve(
                        &f,
                        VideoWant {
                            epoch: 8,
                            issue: 2,
                            ..wanted
                        },
                    )?,
                    "release" => {
                        f.viewer
                            .release_video_slot(f.page, 0, 2)
                            .map_err(|e| format!("{e:?}"))?;
                    }
                    "forget" => {
                        f.viewer.forget(&[f.file]);
                    }
                    "page" => {
                        f.viewer.forget_page(f.page);
                    }
                    "evict" => {
                        f.viewer.insert_file(vec![0; 1024 * 1024]);
                    }
                    _ => return Err("operation".into()),
                }
                resume.wait();
                let reply = finish(session)?;
                assert_eq!(
                    status(&reply)?,
                    if matches!(operation, "supersede" | "switch" | "epoch" | "release") {
                        409
                    } else {
                        410
                    },
                    "{}",
                    String::from_utf8_lossy(&reply)
                );
                assert_eq!(f.viewer.memory_census().frames, 0);
                assert_eq!(f.viewer.memory_census().inflight, 0);
                if matches!(operation, "supersede" | "switch" | "epoch" | "release") {
                    let response = upload(&f, other, &planes(&f, other, 1)?)?;
                    assert_eq!(status(&response)?, 200, "unrelated slot was revoked");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn source_and_frame_must_coexist_not_just_a_response_local_frame() -> Result<(), String> {
        let original = fixture(8, 1024 * 1024, false)?;
        prepare(&original)?;
        let source = original
            .viewer
            .prepare_video_source(original.file, original.page)
            .map_err(|e| format!("{e:?}"))?;
        let source_cost = source.charged_bytes();
        let visible = source.table().codec_config().visible_size;
        let frame_cost = visible.width as usize * visible.height as usize * 12
            + size_of::<crate::preview::HeldFrame>();
        drop(source);
        let budget = source_cost.max(frame_cost) + 1;
        assert!(source_cost + frame_cost > budget);
        let f = fixture(8, budget, false)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let reply = upload(&f, wanted, &planes(&f, wanted, 1)?)?;
        assert_eq!(status(&reply)?, 503, "{}", String::from_utf8_lossy(&reply));
        assert_eq!(f.viewer.memory_census().frames, 0);
        assert_eq!(f.viewer.memory_census().files, 1);
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }
    #[test]
    fn short_payload_releases_actual_body_and_source_owners_without_conversion()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let wire = planes(&f, wanted, 1)?;
        let mut session = session(&f.viewer)?;
        session
            .client
            .write_all(
                headers(
                    &f,
                    "/video-frame",
                    wire.len(),
                    &format!(
                        "Content-Type: application/octet-stream\r\n{}",
                        tuple_headers(wanted)
                    ),
                )
                .as_bytes(),
            )
            .map_err(|e| e.to_string())?;
        session
            .client
            .write_all(wire.get(..49).ok_or("short payload")?)
            .map_err(|e| e.to_string())?;
        session
            .client
            .shutdown(std::net::Shutdown::Write)
            .map_err(|e| e.to_string())?;
        assert_eq!(status(&finish(session)?)?, 400);
        let steps = f.viewer.inflight_steps();
        assert!(steps.iter().any(|step| step.label == "video-payload"));
        assert!(!steps.iter().any(|step| step.label == "video-converted"));
        assert_eq!(f.viewer.memory_census().inflight, 0);
        assert_eq!(f.viewer.memory_census().frames, 0);
        Ok(())
    }

    #[test]
    fn coalesced_keepalive_body_preserves_the_following_request_and_releases_read_ahead_charge()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let wire = planes(&f, wanted, 1)?;
        let mut session = session(&f.viewer)?;
        let header = headers(
            &f,
            "/video-frame",
            wire.len(),
            &format!(
                "Content-Type: application/octet-stream\r\n{}",
                tuple_headers(wanted)
            ),
        )
        .replace("Connection: close", "Connection: keep-alive");
        let mut combined = header.into_bytes();
        combined.extend(&wire);
        combined.extend(headers(&f, "/video-want", 0, &tuple_headers(wanted)).as_bytes());
        session
            .client
            .write_all(&combined)
            .map_err(|e| e.to_string())?;
        let reply = finish(session)?;
        assert_eq!(
            reply
                .windows(12)
                .filter(|bytes| *bytes == b"HTTP/1.1 200")
                .count(),
            2
        );
        assert!(String::from_utf8_lossy(&reply).contains("\"hit\":true"));
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }
    #[test]
    fn streamed_encoded_reply_lease_survives_forget_and_drops_after_actual_delivery()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, true)?;
        prepare(&f)?;
        let cost = f.viewer.memory_census().pressure.used;
        let (reached, resume) = f.viewer.hold_video_upload(UploadStage::Stream);
        let mut session = session(&f.viewer)?;
        session
            .client
            .write_all(headers(&f, "/video-stream", 0, "").as_bytes())
            .map_err(|e| e.to_string())?;
        reached.wait();
        f.viewer.forget(&[f.file]);
        assert_eq!(f.viewer.memory_census().pressure.used, 0);
        assert!(
            f.viewer.memory_census().inflight >= cost,
            "actual stream reader was uncharged"
        );
        resume.wait();
        let reply = finish(session)?;
        assert_eq!(status(&reply)?, 200);
        assert_eq!(body(&reply)?, MP4);
        assert_eq!(f.viewer.memory_census().inflight, 0);
        assert_eq!(f.viewer.memory_census().files, 0);
        Ok(())
    }
    #[test]
    fn source_eviction_at_the_actual_reservation_boundary_refuses_before_frame_insertion()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let wire = planes(&f, wanted, 1)?;
        f.viewer.evict_video_after_next_reservation();
        let reply = upload(&f, wanted, &wire)?;
        assert_eq!(status(&reply)?, 410);
        assert_eq!(f.viewer.memory_census().files, 0);
        assert_eq!(f.viewer.memory_census().frames, 0);
        assert_eq!(f.viewer.memory_census().inflight, 0);
        assert!(
            f.viewer
                .inflight_steps()
                .iter()
                .any(|step| step.label == "video-converted" && step.inflight > 0)
        );
        Ok(())
    }
    #[test]
    fn unavailable_source_or_body_permits_refuse_before_payload_allocation() -> Result<(), String> {
        let unavailable = fixture(8, 1024 * 1024, true)?;
        unavailable.viewer.shut_decode_workers();
        let reply = ask(&unavailable, "/video-source", "", &[])?;
        assert_eq!(status(&reply)?, 503);
        assert_eq!(unavailable.viewer.memory_census().inflight, 0);
        let f = fixture(8, 1024 * 1024, true)?;
        prepare(&f)?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let wire = planes(&f, wanted, 1)?;
        f.viewer.shut_decode_workers();
        let mut session = session(&f.viewer)?;
        session
            .client
            .write_all(
                headers(
                    &f,
                    "/video-frame",
                    wire.len(),
                    &format!(
                        "Content-Type: application/octet-stream\r\n{}",
                        tuple_headers(wanted)
                    ),
                )
                .as_bytes(),
            )
            .map_err(|e| e.to_string())?;
        session
            .client
            .write_all(wire.get(..48).ok_or("fixed envelope")?)
            .map_err(|e| e.to_string())?;
        assert_eq!(status(&finish(session)?)?, 503);
        assert!(
            !f.viewer
                .inflight_steps()
                .iter()
                .any(|step| step.label == "video-payload" || step.label == "video-converted")
        );
        assert_eq!(f.viewer.memory_census().inflight, 0);
        assert_eq!(f.viewer.memory_census().frames, 0);
        Ok(())
    }

    #[test]
    fn source_refusals_distinguish_nonvideo_and_mpeg2_without_echoing_input() -> Result<(), String>
    {
        let f = fixture(8, 1024 * 1024, false)?;
        // F-242: bytes in no container under an MPEG-2 syntax now reach the
        // demuxer, and a 4:2:2 sequence, Table 6-5's chroma_format 10, is
        // the session's own named refusal.
        let mut four_two_two = MPEG2_GOP4.to_vec();
        let extension = four_two_two
            .windows(5)
            .position(|bytes| {
                bytes.get(..4) == Some(&[0, 0, 1, 0xB5][..])
                    && bytes.get(4).is_some_and(|b| b >> 4 == 1)
            })
            .ok_or("sequence extension")?;
        let byte = four_two_two
            .get_mut(extension + 5)
            .ok_or("extension byte")?;
        *byte = (*byte & !0b0000_0110) | 0b0000_0100;
        for (bytes, code) in [
            (b"not a video".to_vec(), "video-instance"),
            (
                synthetic_video_instance(b"not MPEG2 ", MPEG2_MP_ML, 2)?,
                "video-demux",
            ),
            (
                synthetic_video_instance(&four_two_two, MPEG2_MP_ML, 2)?,
                "video-mpeg2",
            ),
        ] {
            let file = f
                .viewer
                .insert_posted(bytes, None, None, Some(f.page))
                .ok_or("post")?;
            let target = Fixture {
                viewer: Arc::clone(&f.viewer),
                file,
                page: f.page,
            };
            let reply = ask(&target, "/video-source", "", &[])?;
            assert_eq!(status(&reply)?, 400);
            assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some(code));
            assert_eq!(body(&reply)?, b"the folder video request was refused");
            // Q4: the MPEG-2 refusal names its structure, a name this build
            // wrote, and no other refusal carries one.
            let reason = reply_header(&reply, "X-Ocelli-Video-Reason");
            if code == "video-mpeg2" {
                assert!(
                    reason.is_some_and(|name| name.contains("MPEG-2")),
                    "{reason:?}"
                );
            } else {
                assert_eq!(reason, None);
            }
            assert!(
                f.viewer.file_bytes(file).is_some(),
                "invalid preparation discarded original"
            );
        }
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }
    fn mpeg2_fixture(stream: &[u8], monochrome: bool, scheduled: bool) -> Result<Fixture, String> {
        let config = ViewerConfig {
            cache_bytes: 64 * 1024 * 1024,
        };
        let viewer = Arc::new(if scheduled {
            Viewer::server(config)
        } else {
            Viewer::new(config)
        });
        let page = PageToken::parse(PAGE_TOKEN).ok_or("page")?;
        let bytes =
            crate::video_source::synthetic_video_instance_as(stream, MPEG2_MP_ML, 12, monochrome)?;
        let file = viewer
            .insert_posted(bytes, None, None, Some(page))
            .ok_or("post")?;
        Ok(Fixture { viewer, file, page })
    }

    /// One want, answered by a decode in this process, F-242 Q1.
    fn want_sample(f: &Fixture, sample: u32, issue: u64) -> Result<Vec<u8>, String> {
        let want = VideoWant {
            page: f.page,
            file: f.file,
            slot: 0,
            issue,
            sample,
            epoch: 1,
        };
        ask(f, "/video-want", &tuple_headers(want), &[])
    }

    fn json(reply: &[u8]) -> Result<serde_json::Value, String> {
        serde_json::from_slice(body(reply)?).map_err(|e| e.to_string())
    }

    /// F-242 Approach step 7, natively: an MPEG-2 file plays in the local
    /// process. The source says the process produces its frames and keeps
    /// its stream, each want decodes and holds the frame before it answers
    /// a hit, and the page's draw of frame n is the same bytes whatever
    /// order the frames were asked for in and whichever container carried
    /// the stream. AC7's frame codes are step 8's, on the identity clips.
    #[test]
    fn mpeg2_plays_in_the_local_process_in_any_order_and_container() -> Result<(), String> {
        let orders: [&[u32]; 2] = [
            &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            &[9, 2, 11, 0, 6, 3, 10, 1, 7, 4, 8, 5],
        ];
        let mut reference: Option<Vec<Vec<u8>>> = None;
        for (index, (container, stream)) in MPEG2_CONTAINERS.iter().enumerate() {
            let f = mpeg2_fixture(stream, false, index % 2 == 1)?;
            let source = ask(&f, "/video-source", "", &[])?;
            assert_eq!(
                status(&source)?,
                200,
                "{}",
                String::from_utf8_lossy(&source)
            );
            let facts = json(&source)?;
            assert_eq!(
                facts.pointer("/producer").and_then(|v| v.as_str()),
                Some("native")
            );
            assert_eq!(
                facts.pointer("/photometric").and_then(|v| v.as_str()),
                Some("YBR_PARTIAL_420")
            );
            assert_eq!(
                facts.pointer("/container").and_then(|v| v.as_str()),
                Some(*container)
            );
            assert_eq!(
                facts
                    .pointer("/samples")
                    .and_then(serde_json::Value::as_u64),
                Some(12)
            );
            let stream_reply = ask(&f, "/video-stream", "", &[])?;
            assert_eq!(status(&stream_reply)?, 400);
            assert_eq!(
                reply_header(&stream_reply, "X-Ocelli-Error"),
                Some("video-producer")
            );
            let order = orders.get(index % 2).ok_or("order")?;
            let mut drawn = vec![Vec::new(); 12];
            for (issue, &sample) in (1_u64..).zip(order.iter()) {
                let reply = want_sample(&f, sample, issue)?;
                assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
                assert_eq!(
                    json(&reply)?.pointer("/hit"),
                    Some(&serde_json::Value::Bool(true))
                );
                let preview = ask(
                    &f,
                    "/preview",
                    &format!("X-Ocelli-Frame: {sample}\r\n"),
                    &[],
                )?;
                assert_eq!(
                    status(&preview)?,
                    200,
                    "{}",
                    String::from_utf8_lossy(&preview)
                );
                *drawn
                    .get_mut(usize::try_from(sample).map_err(|_| "sample")?)
                    .ok_or("sample")? = body(&preview)?.to_vec();
            }
            // A held frame answers its next want without a decode.
            let again = want_sample(&f, 4, 100)?;
            assert_eq!(
                json(&again)?.pointer("/hit"),
                Some(&serde_json::Value::Bool(true))
            );
            assert_ne!(
                drawn.first(),
                drawn.get(5),
                "the clip's frames are not distinct"
            );
            match &reference {
                None => reference = Some(drawn),
                Some(first) => assert_eq!(first, &drawn, "{container} drew different frames"),
            }
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    /// Plan item 5 through the route: a MONOCHROME2 MPEG-2 file is held as
    /// its Y plane's stored values, so the readout at a pixel is the stored
    /// Y sample there, and the source names its photometric for the page's
    /// chroma-not-drawn sentence.
    #[test]
    fn a_monochrome2_mpeg2_file_reads_its_stored_y_values() -> Result<(), String> {
        let f = mpeg2_fixture(MPEG2_GOP4, true, false)?;
        let source = ask(&f, "/video-source", "", &[])?;
        assert_eq!(
            json(&source)?
                .pointer("/photometric")
                .and_then(|v| v.as_str()),
            Some("MONOCHROME2")
        );
        // Lead ruling S3: the expected value is the colour file's own Y,
        // the first plane of its I420 copy through the colour path, so the
        // monochrome branch is not compared with itself.
        let expected = crate::video_source::PreparedFolderVideo::prepare(
            &crate::video_source::synthetic_video_instance_as(MPEG2_GOP4, MPEG2_MP_ML, 12, false)?,
        )
        .map_err(|e| format!("{e:?}"))?;
        let native = expected.mpeg2().ok_or("no session")?;
        for (issue, sample) in (1_u64..).zip([5_u32, 0, 11]) {
            let reply = want_sample(&f, sample, issue)?;
            assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
            let luma = native
                .decode(sample, 64, 64, |bytes| {
                    Ok::<_, crate::video_source::SourceError>(bytes.to_vec())
                })
                .map_err(|e| e.to_string())?;
            // Pixel (row 10, column 20) is luma index 10 * 64 + 20.
            let stored = f64::from(*luma.get(10 * 64 + 20).ok_or("luma")?);
            let value = ask(
                &f,
                "/value",
                &format!("X-Ocelli-Frame: {sample}\r\nX-Ocelli-Points: 20.5,10.5\r\n"),
                &[],
            )?;
            assert_eq!(status(&value)?, 200, "{}", String::from_utf8_lossy(&value));
            assert_eq!(
                json(&value)?
                    .pointer("/points/0/value")
                    .and_then(serde_json::Value::as_f64),
                Some(stored),
                "{}",
                String::from_utf8_lossy(&value)
            );
            let preview = ask(
                &f,
                "/preview",
                &format!("X-Ocelli-Frame: {sample}\r\n"),
                &[],
            )?;
            assert_eq!(
                status(&preview)?,
                200,
                "{}",
                String::from_utf8_lossy(&preview)
            );
        }
        Ok(())
    }

    /// Lead ruling S4 through the routes: a 63 by 63 colour file is refused
    /// at `/video-source`, and the MONOCHROME2 file of the same stream plays,
    /// its bottom right visible sample the colour clip's Y at row 62,
    /// column 62, because the coded frame is unchanged.
    #[test]
    fn an_odd_mpeg2_size_plays_only_as_monochrome2() -> Result<(), String> {
        use crate::video_source::mpeg2_fixtures::with_size;
        let odd = with_size(MPEG2_GOP4, 63, 63);
        let colour = mpeg2_fixture(&odd, false, false)?;
        let refused = ask(&colour, "/video-source", "", &[])?;
        assert_eq!(status(&refused)?, 400);
        assert_eq!(
            reply_header(&refused, "X-Ocelli-Error"),
            Some("video-mpeg2")
        );
        let mono = mpeg2_fixture(&odd, true, false)?;
        assert_eq!(status(&ask(&mono, "/video-source", "", &[])?)?, 200);
        let reply = want_sample(&mono, 7, 1)?;
        assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
        let full = crate::video_source::PreparedFolderVideo::prepare(
            &crate::video_source::synthetic_video_instance(MPEG2_GOP4, MPEG2_MP_ML, 12)?,
        )
        .map_err(|e| format!("{e:?}"))?;
        let stored = full
            .mpeg2()
            .ok_or("no session")?
            .decode(7, 64, 64, |bytes| {
                Ok::<_, crate::video_source::SourceError>(bytes.get(62 * 64 + 62).copied())
            })
            .map_err(|e| e.to_string())?
            .ok_or("luma")?;
        let value = ask(
            &mono,
            "/value",
            "X-Ocelli-Frame: 7\r\nX-Ocelli-Points: 62.5,62.5\r\n",
            &[],
        )?;
        assert_eq!(status(&value)?, 200, "{}", String::from_utf8_lossy(&value));
        assert_eq!(
            json(&value)?
                .pointer("/points/0/value")
                .and_then(serde_json::Value::as_f64),
            Some(f64::from(stored))
        );
        Ok(())
    }

    /// Lead ruling S1: a source this process decodes takes no planes from
    /// the page. `/video-frame` refuses it as `video-producer` for a colour
    /// and a MONOCHROME2 file, after the want has decoded and held the frame.
    #[test]
    fn a_natively_decoded_mpeg2_source_refuses_posted_planes() -> Result<(), String> {
        for monochrome in [false, true] {
            let f = mpeg2_fixture(MPEG2_GOP4, monochrome, false)?;
            assert_eq!(status(&ask(&f, "/video-source", "", &[])?)?, 200);
            let want = VideoWant {
                page: f.page,
                file: f.file,
                slot: 0,
                issue: 1,
                sample: 2,
                epoch: 1,
            };
            assert_eq!(status(&want_sample(&f, 2, 1)?)?, 200);
            let reply = upload(&f, want, &planes(&f, want, 1)?)?;
            assert_eq!(status(&reply)?, 400, "{}", String::from_utf8_lossy(&reply));
            assert_eq!(
                reply_header(&reply, "X-Ocelli-Error"),
                Some("video-producer")
            );
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[test]
    #[ignore = "requires the platform video decoder hardware"]
    fn native_video_cannot_publish_after_a_slot_release_or_file_retirement() -> Result<(), String> {
        for forget in [false, true] {
            let mut viewer = Viewer::server(ViewerConfig {
                cache_bytes: 8 * 1024 * 1024,
            });
            viewer.enable_native_platform_video();
            let viewer = Arc::new(viewer);
            let page = PageToken::parse(PAGE_TOKEN).ok_or("page")?;
            let file = viewer
                .insert_posted(
                    synthetic_video_instance(MP4, "1.2.840.10008.1.2.4.102", 60)?,
                    None,
                    None,
                    Some(page),
                )
                .ok_or("post")?;
            let f = Fixture { viewer, page, file };
            let source = ask(&f, "/video-source", "", &[])?;
            assert_eq!(
                json(&source)?
                    .get("producer")
                    .and_then(serde_json::Value::as_str),
                Some("native")
            );
            assert_eq!(status(&want_sample(&f, 0, 1)?)?, 200);

            let pending = VideoWant {
                page,
                file,
                slot: 0,
                issue: 2,
                sample: 3,
                epoch: 1,
            };
            let (reached, resume) = f.viewer.hold_video_upload(UploadStage::Converted);
            let mut connection = session(&f.viewer)?;
            connection
                .client
                .write_all(headers(&f, "/video-want", 0, &tuple_headers(pending)).as_bytes())
                .map_err(|err| err.to_string())?;
            reached.wait();
            let revoked = if forget {
                f.viewer.forget(&[file]);
                Ok(())
            } else {
                f.viewer
                    .release_video_slot(page, 0, 3)
                    .map_err(|err| format!("{err:?}"))
            };
            resume.wait();
            revoked?;
            let reply = finish(connection)?;
            assert_eq!(status(&reply)?, if forget { 410 } else { 409 });
            assert_eq!(f.viewer.memory_census().frames, if forget { 0 } else { 1 });
            if !forget {
                f.viewer.forget(&[file]);
            }
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    /// The held frame of an MPEG-2 source has one kind: converted RGB for a
    /// colour file and the packed Y plane for a MONOCHROME2 file. A frame of
    /// the other kind is refused at commit, M4 and M4b of review pass 1.
    #[test]
    fn an_mpeg2_held_frame_must_be_the_kind_its_photometric_draws() -> Result<(), String> {
        for monochrome in [false, true] {
            let f = mpeg2_fixture(MPEG2_GOP4, monochrome, false)?;
            assert_eq!(status(&ask(&f, "/video-source", "", &[])?)?, 200);
            let want = VideoWant {
                page: f.page,
                file: f.file,
                slot: 0,
                issue: 1,
                sample: 3,
                epoch: 1,
            };
            assert_eq!(status(&want_sample(&f, 3, 1)?)?, 200);
            let lease = f
                .viewer
                .video_frame_source(want)
                .map_err(|e| format!("{e:?}"))?;
            let packed = crate::preview::held_from_video_luma(
                lease.metadata_part10(),
                3,
                12,
                64,
                64,
                vec![16; 64 * 64],
            )
            .map_err(|e| format!("{e:?}"))?;
            let converted = crate::preview::HeldFrame::converted(crate::preview::ConvertedFrame {
                index: 3,
                frames: 12,
                width: 64,
                height: 64,
                rgb: vec![ocelli_pixel::Rgb::BLACK; 64 * 64],
                source_icc: false,
                facts: Err(crate::preview::PreviewError::Frame),
                calibration: Err(crate::preview::PreviewError::Frame),
            })
            .map_err(|e| format!("{e:?}"))?;
            let (wrong, right) = if monochrome {
                (converted, packed)
            } else {
                (packed, converted)
            };
            let counter = f.viewer.inflight_counter();
            assert!(
                f.viewer
                    .commit_video_frame(
                        want,
                        &lease,
                        InflightCharge::empty(Arc::clone(&counter)),
                        wrong
                    )
                    .is_err(),
                "a frame of the other kind was held, monochrome {monochrome}"
            );
            assert!(
                f.viewer
                    .commit_video_frame(want, &lease, InflightCharge::empty(counter), right)
                    .is_ok(),
                "the frame of its own kind was refused, monochrome {monochrome}"
            );
        }
        Ok(())
    }

    /// The readout `/value` gives at row 0, column 16 of sample 0 of
    /// `mpeg2_gop4`, whose stored Y, Cb and Cr there the test reads from the
    /// codec's own I420 copy and pins.
    fn mpeg2_rgb_at(stream: &[u8]) -> Result<[f64; 3], String> {
        let source = crate::video_source::PreparedFolderVideo::prepare(
            &crate::video_source::synthetic_video_instance(stream, MPEG2_MP_ML, 12)?,
        )
        .map_err(|e| format!("{e:?}"))?;
        let ybr = source
            .mpeg2()
            .ok_or("no session")?
            .decode(0, 64, 64, |bytes| {
                // Luma at 0 * 64 + 16, chroma at 0 * 32 + 8 in each plane.
                Ok::<_, crate::video_source::SourceError>([
                    bytes.get(16).copied(),
                    bytes.get(4_096 + 8).copied(),
                    bytes.get(5_120 + 8).copied(),
                ])
            })
            .map_err(|e| e.to_string())?;
        assert_eq!(
            ybr,
            [Some(156), Some(58), Some(24)],
            "the clip's sample moved"
        );
        let f = mpeg2_fixture(stream, false, false)?;
        assert_eq!(status(&ask(&f, "/video-source", "", &[])?)?, 200);
        assert_eq!(status(&want_sample(&f, 0, 1)?)?, 200);
        let value = ask(
            &f,
            "/value",
            "X-Ocelli-Frame: 0\r\nX-Ocelli-Points: 16.5,0.5\r\n",
            &[],
        )?;
        assert_eq!(status(&value)?, 200, "{}", String::from_utf8_lossy(&value));
        let value = json(&value)?;
        let mut rgb = [0.0; 3];
        for (channel, slot) in rgb.iter_mut().enumerate() {
            *slot = value
                .pointer(&format!("/points/0/rgb/{channel}"))
                .and_then(serde_json::Value::as_f64)
                .ok_or("rgb")?;
        }
        Ok(rgb)
    }

    /// Lead ruling S2: the matrix and the chroma order, pinned by hand.
    ///
    /// H.262 (02/2000) 6.3.6 quantises Y = 219 E'Y + 16, Cb = 224 E'PB + 128
    /// and Cr = 224 E'PR + 128, so the stored 156, 58 and 24 are E'Y = 140 /
    /// 219, E'PB = -70 / 224 and E'PR = -104 / 224. Solving Table 6-9's
    /// three forward equations for E'R, E'G and E'B, and scaling by 255:
    ///
    /// - matrix 1, BT.709, E'Y = 0.7154 E'G + 0.0721 E'B + 0.2125 E'R,
    ///   E'PB = -0.386 E'G + 0.500 E'B - 0.115 E'R and E'PR = -0.454 E'G -
    ///   0.046 E'B + 0.500 E'R, gives R -23.531, G 233.309, B 15.327.
    /// - no description, PS3.3's BT.601 by plan item 4, Table 6-9's 5 and 6,
    ///   E'Y = 0.587 E'G + 0.114 E'B + 0.299 E'R, E'PB = -0.331 E'G + 0.500
    ///   E'B - 0.169 E'R and E'PR = -0.419 E'G - 0.081 E'B + 0.500 E'R,
    ///   gives R -2.862, G 274.954, B 21.677.
    ///
    /// Table 6-9 prints its chroma rows to three decimals, and the build's
    /// matrices are H.273's for BT.709 and PS3.3's for BT.601, so the two
    /// differ by at most 0.1814 of 255 at this pixel, measured divergence
    /// under D14. The 0.25 tolerance admits that and nothing near the
    /// other matrix, 20 or more apart, or swapped chroma.
    #[test]
    fn mpeg2_rgb_follows_the_stream_matrix_by_hand() -> Result<(), String> {
        use crate::video_source::mpeg2_fixtures::{
            M2V, with_display_matrix, without_display_extension,
        };
        let cases: [(&str, Vec<u8>, [f64; 3]); 2] = [
            (
                "BT.709",
                with_display_matrix(M2V, 1),
                [-23.531, 233.309, 15.327],
            ),
            (
                "BT.601, no description",
                without_display_extension(M2V),
                [-2.862, 274.954, 21.677],
            ),
        ];
        for (name, stream, expected) in cases {
            let rgb = mpeg2_rgb_at(&stream)?;
            for (channel, (got, want)) in rgb.iter().zip(expected).enumerate() {
                assert!(
                    (got - want).abs() <= 0.25,
                    "{name} channel {channel}: {got} for {want}"
                );
            }
        }
        Ok(())
    }

    /// Review pass 2's smell, through the route: an MPEG-2 source's facts
    /// name the stream as the colour source, never the container box. The
    /// committed MP4's stream says matrix 6, so its facts carry the
    /// stream's own description and the page reads BT.601 and the studio
    /// range from the stream. With the display extension stripped, the rule
    /// chooses nothing, so the facts carry no colour and the page names the
    /// PS3.3 default the stream's silence gives, never ColrBox.
    #[test]
    fn mpeg2_facts_name_the_stream_as_the_colour_source() -> Result<(), String> {
        use crate::video_source::mpeg2_fixtures::without_display_extension;
        let f = mpeg2_fixture(MPEG2_MP4, false, false)?;
        let reply = ask(&f, "/video-source", "", &[])?;
        assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
        let facts = json(&reply)?;
        assert_eq!(
            facts
                .pointer("/colour/codePointSource")
                .and_then(|v| v.as_str()),
            Some("SequenceDisplayExtension")
        );
        assert_eq!(
            facts
                .pointer("/colour/rangeSource")
                .and_then(|v| v.as_str()),
            Some("SequenceDisplayExtension")
        );
        assert_eq!(
            facts
                .pointer("/colour/matrixCoefficients")
                .and_then(serde_json::Value::as_u64),
            Some(6)
        );
        assert_eq!(
            facts
                .pointer("/colour/fullRange")
                .and_then(serde_json::Value::as_bool),
            Some(false)
        );
        let bare = mpeg2_fixture(&without_display_extension(MPEG2_MP4), false, false)?;
        let reply = ask(&bare, "/video-source", "", &[])?;
        assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
        assert_eq!(
            json(&reply)?.pointer("/colour"),
            Some(&serde_json::Value::Null)
        );
        assert!(
            !String::from_utf8_lossy(body(&reply)?).contains("ColrBox"),
            "the facts name the container box"
        );
        Ok(())
    }

    /// AC10 through the route: a corrupt slice refuses its frame by name,
    /// holds nothing for it, and every frame held before it stays held.
    #[test]
    fn a_corrupt_mpeg2_slice_is_refused_by_name_and_keeps_held_frames() -> Result<(), String> {
        let mut stream = MPEG2_GOP4.to_vec();
        let pictures: Vec<usize> = stream
            .windows(4)
            .enumerate()
            .filter(|(_, bytes)| *bytes == [0, 0, 1, 0])
            .map(|(at, _)| at)
            .collect();
        let last = *pictures.last().ok_or("pictures")?;
        let slice = stream
            .windows(4)
            .skip(last)
            .position(|bytes| bytes == [0, 0, 1, 1])
            .ok_or("slice")?
            + last;
        for byte in stream.get_mut(slice + 6..slice + 14).ok_or("slice bytes")? {
            *byte = 0xFF;
        }
        let f = mpeg2_fixture(&stream, false, false)?;
        assert_eq!(status(&ask(&f, "/video-source", "", &[])?)?, 200);
        let mut refused = Vec::new();
        let mut held = Vec::new();
        for (issue, sample) in (1_u64..).zip(0_u32..12) {
            let reply = want_sample(&f, sample, issue)?;
            match status(&reply)? {
                200 => held.push(sample),
                400 => {
                    assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some("video-mpeg2"));
                    assert!(reply_header(&reply, "X-Ocelli-Video-Reason").is_some());
                    assert_eq!(body(&reply)?, b"the folder video request was refused");
                    let preview = ask(
                        &f,
                        "/preview",
                        &format!("X-Ocelli-Frame: {sample}\r\n"),
                        &[],
                    )?;
                    assert_ne!(status(&preview)?, 200, "a refused frame was drawn");
                    refused.push(sample);
                }
                other => return Err(format!("sample {sample} gave {other}")),
            }
        }
        assert!(!refused.is_empty(), "the corrupt slice decoded");
        assert!(
            !held.is_empty(),
            "no frame before the corrupt slice decoded"
        );
        for (issue, &sample) in (200_u64..).zip(&held) {
            let reply = want_sample(&f, sample, issue)?;
            assert_eq!(
                json(&reply)?.pointer("/hit"),
                Some(&serde_json::Value::Bool(true))
            );
        }
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }

    fn ordinary_rgb_instance() -> Result<Vec<u8>, String> {
        use dicom_core::{DataElement, Tag, VR, value::PrimitiveValue};
        let palette = crate::colour::palette_admission_fixture(false)?;
        let mut object = ocelli_dicom::parse_part10(&palette)
            .map_err(|e| e.to_string())?
            .into_object();
        object.put(DataElement::new(
            Tag(0x0028, 0x0002),
            VR::US,
            PrimitiveValue::from(3_u16),
        ));
        object.put(DataElement::new(
            Tag(0x0028, 0x0006),
            VR::US,
            PrimitiveValue::from(0_u16),
        ));
        object.put(DataElement::new(
            Tag(0x0028, 0x0004),
            VR::CS,
            PrimitiveValue::from("RGB"),
        ));
        object.put(DataElement::new(
            Tag(0x7fe0, 0x0010),
            VR::OB,
            PrimitiveValue::from(vec![10_u8, 20, 30, 200, 100, 50]),
        ));
        let mut rgb = Vec::new();
        object.write_all(&mut rgb).map_err(|e| e.to_string())?;
        Ok(rgb)
    }

    #[test]
    fn ordinary_images_are_distinct_from_malformed_genuine_video_before_fallback()
    -> Result<(), String> {
        let rgb = ordinary_rgb_instance()?;
        let mono = crate::synthetic::slice(0).ok_or("ordinary mono fixture")?;
        for (bytes, expected_rgb) in [(mono, false), (rgb, true)] {
            let f = fixture(8, 1024 * 1024, false)?;
            let file = f
                .viewer
                .insert_posted(bytes, None, None, Some(f.page))
                .ok_or("ordinary post")?;
            // The ordinary image must be the sole live owner of this page.
            // Otherwise the fixture video could mask a lost page association.
            f.viewer.forget(&[f.file]);
            assert_eq!(f.viewer.memory_census().files, 1);
            assert_eq!(f.viewer.memory_census().frames, 0);
            let ordinary = Fixture {
                viewer: Arc::clone(&f.viewer),
                file,
                page: f.page,
            };
            let original = f.viewer.file_bytes(file).ok_or("ordinary bytes")?;
            let before = f.viewer.memory_census();
            let reply = ask(&ordinary, "/video-source", "", &[])?;
            assert_eq!(status(&reply)?, 400);
            assert!(
                String::from_utf8_lossy(&reply).contains("X-Ocelli-Error: video-not-video\r\n")
            );
            assert_eq!(body(&reply)?, b"the folder video request was refused");
            let still_live = f
                .viewer
                .file_bytes(file)
                .ok_or("ordinary bytes disappeared")?;
            assert!(Arc::ptr_eq(&original, &still_live));
            assert_eq!(f.viewer.memory_census().pressure.used, before.pressure.used);
            assert_eq!(f.viewer.memory_census().files, before.files);
            assert_eq!(f.viewer.memory_census().inflight, 0);
            let release = ask(
                &ordinary,
                "/video-release",
                "X-Ocelli-Video-Slot: 0\r\nX-Ocelli-Video-Issue: 1\r\n",
                &[],
            )?;
            assert_eq!(status(&release)?, 200, "ordinary page ownership was lost");
            let mut session = session(&f.viewer)?;
            session
                .client
                .write_all(headers(&ordinary, "/preview", 0, "").as_bytes())
                .map_err(|e| e.to_string())?;
            let preview = finish_with_decodes(session, 1)?;
            assert_eq!(
                status(&preview)?,
                200,
                "ordinary image preview policy changed"
            );
            if expected_rgb {
                assert_eq!(body(&preview)?, &[10, 20, 30, 200, 100, 50]);
            }
        }
        let f = fixture(8, 1024 * 1024, false)?;
        let mut broken = synthetic_video_instance(MP4, "1.2.840.10008.1.2.4.102", 2)?;
        let needle = [0x28, 0, 2, 0, b'U', b'S', 2, 0];
        let offset = broken
            .windows(8)
            .position(|bytes| bytes == needle)
            .ok_or("video sample declaration")?
            + 8;
        broken
            .get_mut(offset..offset + 2)
            .ok_or("video declaration bytes")?
            .copy_from_slice(&1_u16.to_le_bytes());
        let file = f
            .viewer
            .insert_posted(broken, None, None, Some(f.page))
            .ok_or("broken video post")?;
        let target = Fixture {
            viewer: Arc::clone(&f.viewer),
            file,
            page: f.page,
        };
        let original = f.viewer.file_bytes(file).ok_or("broken video bytes")?;
        let reply = ask(&target, "/video-source", "", &[])?;
        assert_eq!(status(&reply)?, 400);
        assert!(String::from_utf8_lossy(&reply).contains("X-Ocelli-Error: video-instance\r\n"));
        assert!(!String::from_utf8_lossy(&reply).contains("video-not-video"));
        assert!(Arc::ptr_eq(
            &original,
            &f.viewer
                .file_bytes(file)
                .ok_or("broken video disappeared")?
        ));
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }
    fn post_original_body(
        f: &Fixture,
        path: &str,
        bytes: &[u8],
        image_decodes: u64,
    ) -> Result<Vec<u8>, String> {
        let mut session = session(&f.viewer)?;
        let header = format!(
            "POST {path} HTTP/1.1\r\nHost: local\r\nConnection: close\r\nX-Ocelli-Page: {}\r\nContent-Length: {}\r\n\r\n",
            f.page.header_value(),
            bytes.len()
        );
        session
            .client
            .write_all(header.as_bytes())
            .map_err(|e| e.to_string())?;
        session.client.write_all(bytes).map_err(|e| e.to_string())?;
        finish_with_decodes(session, image_decodes)
    }
    fn reply_header<'a>(reply: &'a [u8], name: &str) -> Option<&'a str> {
        let text = std::str::from_utf8(reply).ok()?;
        text.split("\r\n").find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.eq_ignore_ascii_case(name).then(|| value.trim())
        })
    }

    #[test]
    fn native_c4_scan_classifies_existing_resolved_syntax_even_when_unheld() -> Result<(), String> {
        let mono = crate::synthetic::slice(0).ok_or("mono")?;
        let rgb = ordinary_rgb_instance()?;
        let video = synthetic_video_instance(MP4, "1.2.840.10008.1.2.4.102", 2)?;
        let malformed =
            synthetic_video_instance(b"not a container ", "1.2.840.10008.1.2.4.102", 2)?;
        let mut malformed_declaration = video.clone();
        let pattern = [0x28, 0, 2, 0, b'U', b'S', 2, 0];
        let offset = malformed_declaration
            .windows(8)
            .position(|bytes| bytes == pattern)
            .ok_or("video declaration")?
            + 8;
        malformed_declaration
            .get_mut(offset..offset + 2)
            .ok_or("video declaration value")?
            .copy_from_slice(&1_u16.to_le_bytes());
        let mpeg = synthetic_video_instance(b"not MPEG2 ", "1.2.840.10008.1.2.4.100", 2)?;
        let hevc = synthetic_video_instance(TEN, "1.2.840.10008.1.2.4.107", 2)?;
        for budget in [0, 1024 * 1024] {
            let f = Fixture {
                viewer: Arc::new(Viewer::new(ViewerConfig {
                    cache_bytes: budget,
                })),
                file: FileId {
                    generation: 0,
                    serial: 0,
                },
                page: PageToken::parse(PAGE_TOKEN).ok_or("page")?,
            };
            for (bytes, is_video) in [
                (&mono, false),
                (&rgb, false),
                (&video, true),
                (&malformed, true),
                (&malformed_declaration, true),
                (&mpeg, true),
                (&hevc, true),
            ] {
                let reply = post_original_body(&f, "/file", bytes, 0)?;
                assert_eq!(status(&reply)?, 200);
                let info: serde_json::Value =
                    serde_json::from_slice(body(&reply)?).map_err(|e| e.to_string())?;
                assert_eq!(
                    info.get("videoTransferSyntax"),
                    Some(&serde_json::Value::Bool(is_video))
                );
                assert_eq!(
                    reply_header(&reply, "X-Ocelli-Held"),
                    Some(if budget == 0 { "0" } else { "1" })
                );
                assert_eq!(reply_header(&reply, "X-Ocelli-File").is_some(), budget != 0);
                let direct = post_original_body(&f, "/inspect", bytes, 0)?;
                assert_eq!(status(&direct)?, 200);
                let direct: serde_json::Value =
                    serde_json::from_slice(body(&direct)?).map_err(|e| e.to_string())?;
                assert_eq!(
                    direct.get("videoTransferSyntax"),
                    Some(&serde_json::Value::Bool(is_video))
                );
                if budget == 0 && !is_video {
                    assert_eq!(
                        status(&post_original_body(&f, "/preview", bytes, 1)?)?,
                        200,
                        "ordinary held0 body fallback changed"
                    );
                }
            }
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    #[test]
    fn native_c4_prepared_metadata_keeps_live_identity_and_declared_frame_policy()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        let original = f.viewer.file_bytes(f.file).ok_or("original")?;
        let conformance = ask(&f, "/conformance", "", &[])?;
        assert_eq!(status(&conformance)?, 200);
        for path in ["/headers", "/inspect"] {
            assert_eq!(status(&ask(&f, path, "", &[])?)?, 200);
        }
        prepare(&f)?;
        let source = f
            .viewer
            .prepare_video_source(f.file, f.page)
            .map_err(|e| format!("{e:?}"))?;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        let baseline = f.viewer.memory_census();
        assert!(
            f.viewer.file_bytes(f.file).is_none(),
            "general original-file API changed"
        );
        let headers = ask(&f, "/headers", "", &[])?;
        assert_eq!(status(&headers)?, 200);
        let text = String::from_utf8_lossy(body(&headers)?);
        assert!(text.contains("1.2.840.10008.1.2.4.102"));
        assert!(
            !text.contains("7FE0,0010")
                && !text.contains("7FE0,0008")
                && !text.contains("7FE0,0009")
        );
        let inspection = ask(&f, "/inspect", "", &[])?;
        assert_eq!(status(&inspection)?, 200);
        let info: serde_json::Value =
            serde_json::from_slice(body(&inspection)?).map_err(|e| e.to_string())?;
        assert_eq!(
            info.get("videoTransferSyntax"),
            Some(&serde_json::Value::Bool(true))
        );
        assert_eq!(
            info.get("frames").and_then(serde_json::Value::as_u64),
            Some(2)
        );
        assert!(source.table().samples().len() > 2);
        assert_eq!(
            status(&ask(&f, "/inspect", "X-Ocelli-Frame: 2\r\n", &[])?)?,
            400,
            "metadata declaration bound was replaced by table count"
        );
        assert_eq!(f.viewer.memory_census().files, 1);
        assert_eq!(
            f.viewer.memory_census().pressure.used,
            baseline.pressure.used
        );
        assert_eq!(f.viewer.memory_census().inflight, baseline.inflight);
        assert!(
            f.viewer.video_frame_is_current(wanted, &source),
            "metadata read replaced live source identity"
        );
        // Conformance keeps its original-file contract. The page's truthful
        // browser-File body retry is separate from source metadata and /file.
        assert_eq!(status(&ask(&f, "/conformance", "", &[])?)?, 410);
        let retried = post_original_body(&f, "/conformance", original.as_slice(), 0)?;
        assert_eq!(status(&retried)?, 200);
        assert_eq!(body(&retried)?, body(&conformance)?);
        assert!(f.viewer.video_frame_is_current(wanted, &source));
        assert_eq!(f.viewer.memory_census().files, 1);
        drop(source);
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }

    #[test]
    fn native_c4_metadata_reader_owns_its_charge_after_forget_or_eviction_but_never_authority()
    -> Result<(), String> {
        for forget in [false, true] {
            let f = fixture(8, 1024 * 1024, false)?;
            prepare(&f)?;
            let cost = f.viewer.memory_census().pressure.used;
            let reader = f
                .viewer
                .metadata_reader(f.file)
                .map_err(|e| format!("{e:?}"))?
                .ok_or("reader")?;
            let second = f
                .viewer
                .metadata_reader(f.file)
                .map_err(|e| format!("{e:?}"))?
                .ok_or("second reader")?;
            assert_eq!(
                reader.bytes().as_ptr(),
                second.bytes().as_ptr(),
                "metadata bytes were cloned"
            );
            assert_eq!(f.viewer.memory_census().inflight, 2 * cost);
            drop(second);
            if forget {
                f.viewer.forget(&[f.file]);
            } else {
                f.viewer.insert_file(vec![0; 1024 * 1024]);
            }
            assert_eq!(f.viewer.memory_census().inflight, cost);
            let info = inspect_json(reader.bytes(), 0).map_err(|e| e.to_string())?;
            assert!(info.contains("\"videoTransferSyntax\":true"));
            for path in ["/headers", "/inspect"] {
                assert_eq!(status(&ask(&f, path, "", &[])?)?, 410);
            }
            assert!(
                f.viewer
                    .metadata_reader(f.file)
                    .map_err(|e| format!("{e:?}"))?
                    .is_none()
            );
            assert_eq!(f.viewer.memory_census().inflight, cost);
            drop(reader);
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    #[test]
    fn native_c4_surviving_converted_frame_is_not_metadata_source_authority() -> Result<(), String>
    {
        let f = fixture(8, 1024 * 1024, false)?;
        prepare(&f)?;
        let source_cost = f.viewer.memory_census().pressure.used;
        let wanted = tuple(&f, 0, 1);
        reserve(&f, wanted)?;
        assert_eq!(status(&upload(&f, wanted, &planes(&f, wanted, 1)?)?)?, 200);
        let frame_cost = f
            .viewer
            .memory_census()
            .pressure
            .used
            .checked_sub(source_cost)
            .ok_or("frame cost")?;
        f.viewer.insert_file(vec![0; 1024 * 1024 - frame_cost]);
        assert!(matches!(
            f.viewer.preview_source(f.file, wanted.sample),
            PreviewSource::Hit(_)
        ));
        assert!(
            f.viewer
                .metadata_reader(f.file)
                .map_err(|e| format!("{e:?}"))?
                .is_none()
        );
        for path in ["/headers", "/inspect"] {
            assert_eq!(status(&ask(&f, path, "", &[])?)?, 410);
        }
        assert_eq!(f.viewer.memory_census().inflight, 0);
        Ok(())
    }
    #[test]
    fn native_matrix_refusal_keeps_the_actual_numeric_colour_fact() -> Result<(), String> {
        let original =
            include_bytes!("../../../crates/ocelli-codec/tests/fixtures/video/h264_colr.mp4");
        let marker = original
            .windows(4)
            .position(|bytes| bytes == b"nclx")
            .ok_or("nclx fixture")?;
        for matrix in [1_u16, 2, 5, 6, 9, 65535] {
            let mut stream = original.to_vec();
            stream
                .get_mut(marker + 8..marker + 10)
                .ok_or("matrix field")?
                .copy_from_slice(&matrix.to_be_bytes());
            let table = ocelli_codec::video::demux(&stream, ocelli_codec::video::VideoCodec::H264)
                .map_err(|e| e.to_string())?;
            assert_eq!(
                table
                    .codec_config()
                    .colour
                    .ok_or("colour")?
                    .matrix_coefficients,
                matrix
            );
            let file = synthetic_video_instance(&stream, "1.2.840.10008.1.2.4.102", 2)?;
            let f = Fixture {
                viewer: Arc::new(Viewer::new(ViewerConfig {
                    cache_bytes: 1024 * 1024,
                })),
                file: FileId {
                    generation: 0,
                    serial: 0,
                },
                page: PageToken::parse(PAGE_TOKEN).ok_or("page")?,
            };
            let id = f
                .viewer
                .insert_posted(file, None, None, Some(f.page))
                .ok_or("fixture admission")?;
            let f = Fixture { file: id, ..f };
            let reply = ask(&f, "/video-source", "", &[])?;
            if matches!(matrix, 1 | 2 | 5 | 6) {
                assert_eq!(status(&reply)?, 200);
                assert_eq!(reply_header(&reply, "X-Ocelli-Video-Matrix"), None);
            } else {
                assert_eq!(status(&reply)?, 400);
                assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some("video-colour"));
                assert_eq!(
                    reply_header(&reply, "X-Ocelli-Video-Matrix"),
                    Some(matrix.to_string().as_str())
                );
                assert_eq!(
                    body(&reply)?,
                    format!("matrix_coefficients {matrix} is unsupported").as_bytes()
                );
            }
            assert_eq!(f.viewer.memory_census().inflight, 0);
        }
        Ok(())
    }

    /// A minimal Part 10 instance. With `out_of_order` the data set writes
    /// (0010,0010) before (0008,0080), which PS3.5 7.1 forbids and F-249's
    /// parsed walk names, so a comparison over it is Incomplete. Without it
    /// the elements ascend, as the success case needs.
    fn compare_instance(out_of_order: bool) -> Result<Vec<u8>, String> {
        fn element(
            tag: (u16, u16),
            vr: &[u8; 2],
            value: &[u8],
            long: bool,
        ) -> Result<Vec<u8>, String> {
            let mut out = Vec::new();
            out.extend_from_slice(&tag.0.to_le_bytes());
            out.extend_from_slice(&tag.1.to_le_bytes());
            out.extend_from_slice(vr);
            if long {
                out.extend_from_slice(&[0, 0]);
                out.extend_from_slice(
                    &u32::try_from(value.len())
                        .map_err(|_| "fixture length")?
                        .to_le_bytes(),
                );
            } else {
                out.extend_from_slice(
                    &u16::try_from(value.len())
                        .map_err(|_| "fixture length")?
                        .to_le_bytes(),
                );
            }
            out.extend_from_slice(value);
            Ok(out)
        }
        fn padded(text: &str, pad: u8) -> Vec<u8> {
            let mut text = text.as_bytes().to_vec();
            if !text.len().is_multiple_of(2) {
                text.push(pad);
            }
            text
        }
        let mut meta = element((2, 1), b"OB", &[0, 1], true)?;
        for (tag, value) in [
            ((2, 2), "1.2.840.10008.5.1.4.1.1.7"),
            ((2, 3), "2.25.241001"),
            ((2, 0x10), "1.2.840.10008.1.2.1"),
            ((2, 0x12), "2.25.241"),
        ] {
            meta.extend(element(tag, b"UI", &padded(value, 0), false)?);
        }
        let mut bytes = vec![0_u8; 128];
        bytes.extend_from_slice(b"DICM");
        bytes.extend(element(
            (2, 0),
            b"UL",
            &u32::try_from(meta.len())
                .map_err(|_| "meta length")?
                .to_le_bytes(),
            false,
        )?);
        bytes.extend(meta);
        bytes.extend(element(
            (0x08, 0x16),
            b"UI",
            &padded("1.2.840.10008.5.1.4.1.1.7", 0),
            false,
        )?);
        bytes.extend(element(
            (0x08, 0x18),
            b"UI",
            &padded("2.25.241001", 0),
            false,
        )?);
        let name = element((0x10, 0x10), b"PN", &padded("A^B", b' '), false)?;
        let institution = element((0x08, 0x80), b"LO", &padded("C", b' '), false)?;
        if out_of_order {
            bytes.extend(name);
            bytes.extend(institution);
        } else {
            bytes.extend(institution);
            bytes.extend(name);
        }
        Ok(bytes)
    }

    /// `compare_instance(false)` with a 16-byte native OB Pixel Data last,
    /// long form, so the instance stays in ascending tag order.
    fn compare_pixel_instance() -> Result<Vec<u8>, String> {
        let mut bytes = compare_instance(false)?;
        bytes.extend_from_slice(&0x7FE0_u16.to_le_bytes());
        bytes.extend_from_slice(&0x0010_u16.to_le_bytes());
        bytes.extend_from_slice(b"OB");
        bytes.extend_from_slice(&[0, 0]);
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&[0_u8; 16]);
        Ok(bytes)
    }

    fn compare_body(a: FileId, b: FileId) -> String {
        format!(
            "{{\"a\":\"{}\",\"b\":\"{}\"}}",
            a.header_value(),
            b.header_value()
        )
    }

    /// One request written exactly as given, so a test controls every
    /// header, the absent X-Ocelli-File header included.
    fn ask_raw(f: &Fixture, head: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let mut session = session(&f.viewer)?;
        session
            .client
            .write_all(head.as_bytes())
            .map_err(|e| e.to_string())?;
        session.client.write_all(body).map_err(|e| e.to_string())?;
        finish(session)
    }

    /// A compare request with no X-Ocelli-File header, the shape the page
    /// sends, because the two ids travel in the body.
    fn ask_compare_without_file_header(f: &Fixture, body: &[u8]) -> Result<Vec<u8>, String> {
        let head = format!(
            "POST /metadata/compare HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: {}\r\nX-Ocelli-Page: {}\r\n\r\n",
            body.len(),
            f.page.header_value()
        );
        ask_raw(f, &head, body)
    }

    fn rows_of_reply(reply: &[u8]) -> Result<Vec<serde_json::Value>, String> {
        let rows: serde_json::Value =
            serde_json::from_slice(body(reply)?).map_err(|e| e.to_string())?;
        rows.as_array()
            .cloned()
            .ok_or_else(|| "the compare reply is the row array".to_owned())
    }

    #[test]
    fn compare_route_serves_the_row_json_for_two_held_files() -> Result<(), String> {
        // The video fixture's own instance writes its elements out of order,
        // which F-249 names, so both sides here are conforming instances.
        let f = fixture(8, 1024 * 1024, false)?;
        let first = f
            .viewer
            .insert_posted(compare_instance(false)?, None, None, Some(f.page))
            .ok_or("first post")?;
        let second = f
            .viewer
            .insert_posted(compare_instance(false)?, None, None, Some(f.page))
            .ok_or("second post")?;
        let before = f.viewer.memory_census().inflight;
        let wanted = compare_body(first, second);
        let reply = ask_compare_without_file_header(&f, wanted.as_bytes())?;
        assert_eq!(status(&reply)?, 200);
        assert_eq!(
            reply_header(&reply, "Content-Type"),
            Some("application/json; charset=utf-8")
        );
        // Two identical conforming instances: the four data set elements,
        // in ascending tag order, every one equal.
        let rows = rows_of_reply(&reply)?;
        let tags: Vec<&str> = rows
            .iter()
            .filter_map(|row| row.get("tag").and_then(serde_json::Value::as_str))
            .collect();
        assert_eq!(
            tags,
            ["(0008,0016)", "(0008,0018)", "(0008,0080)", "(0010,0010)"]
        );
        assert!(
            rows.iter()
                .all(|row| row.get("result").and_then(serde_json::Value::as_str) == Some("equal"))
        );
        // No reader and no request body charge outlives the reply, so the
        // census is back where it started. It cannot observe where a pooled
        // body's bytes are freed, which no census records.
        assert_eq!(f.viewer.memory_census().inflight, before);
        Ok(())
    }

    /// The Pixel Data rows of a compare reply, by the three pixel tags.
    /// Encapsulated Pixel Data Value Total Length (7FE0,0003) survives a
    /// source's stripping as an ordinary element and is not among them.
    fn pixel_rows(rows: &[serde_json::Value]) -> Vec<&serde_json::Value> {
        rows.iter()
            .filter(|row| {
                row.get("tag")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|tag| matches!(tag, "(7FE0,0008)" | "(7FE0,0009)" | "(7FE0,0010)"))
            })
            .collect()
    }

    #[test]
    fn compare_route_refuses_an_out_of_order_video_before_and_after_prepare() -> Result<(), String>
    {
        // The fixture's video instance writes (0028,0004) after (0028,0103),
        // so its parse is flagged out of order and F-249's walk names it.
        // Preparing it rewrites the metadata in tag order, and the flag the
        // preparation recorded keeps the same id refused, in either order.
        let f = fixture(8, 1024 * 1024, false)?;
        let other = f
            .viewer
            .insert_posted(compare_pixel_instance()?, None, None, Some(f.page))
            .ok_or("second post")?;
        // A side that is not Part 10 is refused by the parse first, so the
        // video paired with it answers not-part10, before and after prepare.
        let broken = f
            .viewer
            .insert_posted(b"not a part 10 file".to_vec(), None, None, Some(f.page))
            .ok_or("broken post")?;
        let sentence = "the comparison is incomplete, so no rows are reported".as_bytes();
        let refused = |f: &Fixture| -> Result<(), String> {
            for wanted in [compare_body(f.file, other), compare_body(other, f.file)] {
                let reply = ask(f, "/metadata/compare", "", wanted.as_bytes())?;
                assert_eq!(status(&reply)?, 400);
                assert_eq!(
                    reply_header(&reply, "X-Ocelli-Error"),
                    Some("compare-incomplete")
                );
                assert_eq!(body(&reply)?, sentence);
            }
            for wanted in [compare_body(f.file, broken), compare_body(broken, f.file)] {
                let reply = ask(f, "/metadata/compare", "", wanted.as_bytes())?;
                assert_eq!(status(&reply)?, 400);
                assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some("not-part10"));
            }
            Ok(())
        };
        refused(&f)?;
        prepare(&f)?;
        let _source = f
            .viewer
            .prepare_video_source(f.file, f.page)
            .map_err(|e| format!("{e:?}"))?;
        assert!(f.viewer.file_bytes(f.file).is_none());
        refused(&f)
    }

    #[test]
    fn headers_route_keeps_an_out_of_order_video_notice_after_prepare() -> Result<(), String> {
        // The fixture's video instance writes (0028,0004) after (0028,0103),
        // so its posted parse is flagged and /headers carries F-249's notice
        // before preparation. Preparing it rewrites the metadata Part 10 in
        // tag order, and the flag the preparation recorded keeps the notice
        // in the reply, which the parse of the rewritten bytes could no
        // longer raise.
        let f = fixture(8, 1024 * 1024, false)?;
        let notice = "out of tag order";
        let reply = ask(&f, "/headers", "", &[])?;
        assert_eq!(status(&reply)?, 200);
        assert!(
            String::from_utf8_lossy(body(&reply)?).contains(notice),
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        assert_eq!(
            String::from_utf8_lossy(body(&reply)?)
                .matches("\"kind\":\"notice\"")
                .count(),
            1,
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        prepare(&f)?;
        let _source = f
            .viewer
            .prepare_video_source(f.file, f.page)
            .map_err(|e| format!("{e:?}"))?;
        assert!(f.viewer.file_bytes(f.file).is_none());
        let reply = ask(&f, "/headers", "", &[])?;
        assert_eq!(status(&reply)?, 200);
        assert!(
            String::from_utf8_lossy(body(&reply)?).contains(notice),
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        assert_eq!(
            String::from_utf8_lossy(body(&reply)?)
                .matches("\"kind\":\"notice\"")
                .count(),
            1,
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        Ok(())
    }

    #[test]
    fn headers_route_adds_no_notice_to_an_ordered_video() -> Result<(), String> {
        // An ascending video instance is not flagged when it is posted, and
        // its preparation records no flag, so /headers carries no notice
        // before or after the metadata Part 10 is rewritten.
        let f = fixture(8, 1024 * 1024, false)?;
        let video = f
            .viewer
            .insert_posted(
                ordered_video_instance(MP4, "1.2.840.10008.1.2.4.102", 2)?,
                None,
                None,
                Some(f.page),
            )
            .ok_or("video post")?;
        let notice = "out of tag order";
        let head = |id: FileId| -> String {
            format!(
                "POST /headers HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: 0\r\nX-Ocelli-File: {}\r\nX-Ocelli-Page: {}\r\n\r\n",
                id.header_value(),
                f.page.header_value()
            )
        };
        let reply = ask_raw(&f, &head(video), &[])?;
        assert_eq!(status(&reply)?, 200);
        assert!(
            !String::from_utf8_lossy(body(&reply)?).contains(notice),
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        assert_eq!(
            String::from_utf8_lossy(body(&reply)?)
                .matches("\"kind\":\"notice\"")
                .count(),
            0,
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        let _source = f
            .viewer
            .prepare_video_source(video, f.page)
            .map_err(|e| format!("{e:?}"))?;
        assert!(f.viewer.file_bytes(video).is_none());
        let reply = ask_raw(&f, &head(video), &[])?;
        assert_eq!(status(&reply)?, 200);
        assert!(
            !String::from_utf8_lossy(body(&reply)?).contains(notice),
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        assert_eq!(
            String::from_utf8_lossy(body(&reply)?)
                .matches("\"kind\":\"notice\"")
                .count(),
            0,
            "{}",
            String::from_utf8_lossy(body(&reply)?)
        );
        Ok(())
    }

    #[test]
    fn headers_route_adds_no_notice_to_an_ascending_body() -> Result<(), String> {
        // A posted body is the original stream, so its parse reports the
        // order itself and no recorded flag is added. An ascending body
        // carries no notice row in the reply.
        let f = fixture(8, 1024 * 1024, false)?;
        let notice = "out of tag order";
        let reply = post_original_body(
            &f,
            "/headers",
            &ordered_video_instance(MP4, "1.2.840.10008.1.2.4.102", 2)?,
            0,
        )?;
        assert_eq!(status(&reply)?, 200);
        let text = String::from_utf8_lossy(body(&reply)?);
        assert!(!text.contains(notice), "{text}");
        assert_eq!(text.matches("\"kind\":\"notice\"").count(), 0, "{text}");
        Ok(())
    }

    #[test]
    fn compare_route_reads_a_prepared_video_source_through_its_metadata() -> Result<(), String> {
        // An ascending video instance, prepared as a video source, is no
        // longer general file bytes but is still held. Its metadata Part 10
        // is the data set rewritten in tag order with the three pixel tags
        // removed, so the prepared side has no Pixel Data row. The other side
        // holds a 16-byte Pixel Data, which is not compared: a null result,
        // a null prepared cell and the byte-count note, mirrored by order.
        let f = fixture(8, 1024 * 1024, false)?;
        let video = f
            .viewer
            .insert_posted(
                ordered_video_instance(MP4, "1.2.840.10008.1.2.4.102", 2)?,
                None,
                None,
                Some(f.page),
            )
            .ok_or("video post")?;
        let _source = f
            .viewer
            .prepare_video_source(video, f.page)
            .map_err(|e| format!("{e:?}"))?;
        assert!(f.viewer.file_bytes(video).is_none());
        let other = f
            .viewer
            .insert_posted(compare_pixel_instance()?, None, None, Some(f.page))
            .ok_or("second post")?;
        let note = serde_json::json!({"vr": "OB", "value": "16 bytes"});
        for (wanted, video_side, other_side) in [
            (compare_body(video, other), "a", "b"),
            (compare_body(other, video), "b", "a"),
        ] {
            let before = f.viewer.memory_census().inflight;
            let reply = ask(&f, "/metadata/compare", "", wanted.as_bytes())?;
            assert_eq!(status(&reply)?, 200, "{}", String::from_utf8_lossy(&reply));
            let rows = rows_of_reply(&reply)?;
            let pixels = pixel_rows(&rows);
            assert_eq!(pixels.len(), 1, "only the other side's Pixel Data row");
            let pixel = pixels.first().ok_or("pixel row")?;
            assert_eq!(
                pixel.get("tag").and_then(serde_json::Value::as_str),
                Some("(7FE0,0010)")
            );
            assert!(pixel.get("result").is_some_and(serde_json::Value::is_null));
            assert!(
                pixel
                    .get(video_side)
                    .is_some_and(serde_json::Value::is_null)
            );
            assert_eq!(pixel.get(other_side), Some(&note));
            // The video's Photometric Interpretation is read from the
            // prepared metadata, on the video's own side.
            let photometric = rows
                .iter()
                .find(|row| {
                    row.get("tag").and_then(serde_json::Value::as_str) == Some("(0028,0004)")
                })
                .ok_or("photometric row")?;
            assert_eq!(
                photometric.get(video_side),
                Some(&serde_json::json!({"vr": "CS", "value": "YBR_PARTIAL_420"}))
            );
            assert!(
                photometric
                    .get(other_side)
                    .is_some_and(serde_json::Value::is_null)
            );
            // The prepared side's lease is released with the reply, so the
            // census returns to the test's own held lease alone.
            assert_eq!(f.viewer.memory_census().inflight, before);
        }
        Ok(())
    }

    /// F-310 amendment, the ordering traced on the Linux host. A prefetch
    /// decode retires b's posted bytes, so the first compare is 410. The
    /// page holds both files again for the retry, a `/histogram` on the new
    /// a completes its decode first, and the retried compare must still
    /// read a. Without the hold that decode retired a and the retry was 410
    /// again.
    #[test]
    fn compare_retry_reads_a_file_whose_decode_completed_before_it() -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        let a = f
            .viewer
            .insert_posted(compare_instance(false)?, None, None, Some(f.page))
            .ok_or("a")?;
        let b = f
            .viewer
            .insert_posted(compare_instance(false)?, None, None, Some(f.page))
            .ok_or("b")?;
        // The prefetch decode of b.
        drop(
            f.viewer
                .store_frame(b, 0, crate::held::test_packed_frame()?),
        );
        let first = ask_compare_without_file_header(&f, compare_body(a, b).as_bytes())?;
        assert_eq!(status(&first)?, 410);
        // The retry holds both files again, as `POST /file` with
        // `X-Ocelli-Hold: compare-1` does.
        let held = |label: &str| -> Result<FileId, String> {
            let id = f
                .viewer
                .insert_posted(compare_instance(false)?, None, None, Some(f.page))
                .ok_or(format!("{label} again"))?;
            assert!(f.viewer.hold_for_compare(id, f.page, 1));
            Ok(id)
        };
        let (again_a, again_b) = (held("a")?, held("b")?);
        // The /histogram on the new a, which completes a's decode.
        drop(
            f.viewer
                .store_frame(again_a, 0, crate::held::test_packed_frame()?),
        );
        assert!(f.viewer.file_bytes(again_a).is_some());
        // The page's compare carries its page and number, as `sendCompare`
        // sends them.
        let wanted = compare_body(again_a, again_b);
        let retried = ask_raw(
            &f,
            &format!(
                "POST /metadata/compare HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: {}\r\nX-Ocelli-Page: {}\r\nX-Ocelli-Hold: compare-1\r\n\r\n",
                wanted.len(),
                f.page.header_value()
            ),
            wanted.as_bytes(),
        )?;
        assert_eq!(status(&retried)?, 200, "the retried compare lost a file");
        // Settled, so the holds leave and a's bytes go as the decode would
        // have dropped them. b was never decoded and stays held.
        assert!(f.viewer.compare_holds().is_empty());
        assert!(f.viewer.file_bytes(again_a).is_none());
        assert!(f.viewer.file_bytes(again_b).is_some());
        Ok(())
    }

    /// The header is how the page asks for the hold, and only `compare-<n>`
    /// is a hold. `/compare-hold` places one on a file already posted, and
    /// the compare that names the page and its number releases every hold
    /// of the page numbered at or before it, a refused compare included.
    #[test]
    fn a_file_post_with_the_compare_hold_header_is_held_until_a_compare_names_it()
    -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        let page = f.page.header_value();
        let bytes = f
            .viewer
            .file_bytes(f.file)
            .ok_or("fixture bytes")?
            .as_slice()
            .to_vec();
        let post = |hold: &str| {
            ask_raw(
                &f,
                &format!(
                    "POST /file HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: {}\r\nX-Ocelli-Page: {page}\r\n{hold}\r\n",
                    bytes.len()
                ),
                &bytes,
            )
        };
        let posted = post("X-Ocelli-Hold: compare-3\r\n")?;
        assert_eq!(status(&posted)?, 200);
        let id = FileId::parse(reply_header(&posted, "X-Ocelli-File").ok_or("posted id")?)
            .ok_or("posted id form")?;
        assert_eq!(f.viewer.compare_holds(), [id.header_value()]);
        let plain = post("")?;
        assert_eq!(status(&plain)?, 200);
        let plain = FileId::parse(reply_header(&plain, "X-Ocelli-File").ok_or("plain id")?)
            .ok_or("plain id form")?;
        assert_eq!(f.viewer.compare_holds(), [id.header_value()]);
        for refused in [
            "always",
            "compare",
            "compare-",
            "compare-03",
            "compare--1",
            "compare-4294967296",
        ] {
            let other = post(&format!("X-Ocelli-Hold: {refused}\r\n"))?;
            assert_eq!(status(&other)?, 400, "{refused}");
        }
        let hold = |file: &str, extra: &str| {
            ask_raw(
                &f,
                &format!(
                    "POST /compare-hold HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: 0\r\n{file}{extra}\r\n"
                ),
                &[],
            )
        };
        let renewed = hold(
            &format!("X-Ocelli-File: {}\r\n", plain.header_value()),
            &format!("X-Ocelli-Page: {page}\r\nX-Ocelli-Hold: compare-3\r\n"),
        )?;
        assert_eq!(status(&renewed)?, 200);
        assert_eq!(
            f.viewer.compare_holds(),
            [id, plain].map(FileId::header_value)
        );
        let missing = FileId {
            generation: plain.generation,
            serial: plain.serial + 100,
        };
        let gone = hold(
            &format!("X-Ocelli-File: {}\r\n", missing.header_value()),
            &format!("X-Ocelli-Page: {page}\r\nX-Ocelli-Hold: compare-3\r\n"),
        )?;
        assert_eq!(status(&gone)?, 410);
        assert_eq!(reply_header(&gone, "X-Ocelli-Error"), Some("file-gone"));
        let unnamed = hold(
            &format!("X-Ocelli-File: {}\r\n", plain.header_value()),
            &format!("X-Ocelli-Page: {page}\r\n"),
        )?;
        assert_eq!(status(&unnamed)?, 400);
        assert_eq!(
            reply_header(&unnamed, "X-Ocelli-Error"),
            Some("compare-hold")
        );
        // Review pass 2, N1. A compare whose body names no two ids still
        // settles, and releases the page's holds numbered at or before it.
        let compare = |number: u32, wanted: &[u8]| {
            ask_raw(
                &f,
                &format!(
                    "POST /metadata/compare HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: {}\r\nX-Ocelli-Page: {page}\r\nX-Ocelli-Hold: compare-{number}\r\n\r\n",
                    wanted.len()
                ),
                wanted,
            )
        };
        let malformed = compare(2, b"not json")?;
        assert_eq!(status(&malformed)?, 400);
        assert_eq!(reply_header(&malformed, "X-Ocelli-Error"), Some("compare"));
        assert_eq!(
            f.viewer.compare_holds(),
            [id, plain].map(FileId::header_value)
        );
        let malformed = compare(3, b"{}")?;
        assert_eq!(status(&malformed)?, 400);
        assert!(f.viewer.compare_holds().is_empty());
        // Holds again, for the refused compare below.
        let renewed = hold(
            &format!("X-Ocelli-File: {}\r\n", id.header_value()),
            &format!("X-Ocelli-Page: {page}\r\nX-Ocelli-Hold: compare-4\r\n"),
        )?;
        assert_eq!(status(&renewed)?, 200);
        // The fixture's own instance is out of order, so this compare is
        // refused, and the refusal settles the compare all the same.
        let wanted = compare_body(id, f.file);
        let refused = ask_raw(
            &f,
            &format!(
                "POST /metadata/compare HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: {}\r\nX-Ocelli-Page: {page}\r\nX-Ocelli-Hold: compare-4\r\n\r\n",
                wanted.len()
            ),
            wanted.as_bytes(),
        )?;
        assert_eq!(status(&refused)?, 400);
        assert!(f.viewer.compare_holds().is_empty());
        Ok(())
    }

    #[test]
    fn compare_route_answers_gone_for_an_id_the_process_no_longer_holds() -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        let missing = FileId {
            generation: f.file.generation,
            serial: f.file.serial + 1,
        };
        for wanted in [compare_body(f.file, missing), compare_body(missing, f.file)] {
            let reply = ask(&f, "/metadata/compare", "", wanted.as_bytes())?;
            assert_eq!(status(&reply)?, 410);
            assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some("file-gone"));
        }
        Ok(())
    }

    #[test]
    fn compare_route_refuses_a_body_that_names_no_two_file_ids() -> Result<(), String> {
        let f = fixture(8, 1024 * 1024, false)?;
        let held = f.file.header_value();
        for wanted in [
            Vec::from(&b"{}"[..]),
            Vec::from(&b"{\"a\":1,\"b\":2}"[..]),
            Vec::from(b"not json"),
            format!("{{\"a\":\"zz\",\"b\":\"{held}\"}}").into_bytes(),
            format!("{{\"a\":\"{held}\",\"b\":\"zz\"}}").into_bytes(),
        ] {
            let reply = ask(&f, "/metadata/compare", "", &wanted)?;
            assert_eq!(status(&reply)?, 400);
            assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some("compare"));
            assert_eq!(
                body(&reply)?,
                "the body must name two held file ids".as_bytes()
            );
        }
        Ok(())
    }

    #[test]
    fn compare_route_gives_the_headers_refusal_for_a_side_that_is_not_part10() -> Result<(), String>
    {
        let f = fixture(8, 1024 * 1024, false)?;
        let instance = f
            .viewer
            .insert_posted(compare_instance(false)?, None, None, Some(f.page))
            .ok_or("instance post")?;
        let other = f
            .viewer
            .insert_posted(b"not a part 10 file".to_vec(), None, None, Some(f.page))
            .ok_or("other post")?;
        let head = format!(
            "POST /headers HTTP/1.1\r\nHost: local\r\nConnection: close\r\nContent-Length: 0\r\nX-Ocelli-File: {}\r\nX-Ocelli-Page: {}\r\n\r\n",
            other.header_value(),
            f.page.header_value()
        );
        let headers = ask_raw(&f, &head, &[])?;
        assert_eq!(status(&headers)?, 400);
        assert_eq!(reply_header(&headers, "X-Ocelli-Error"), Some("not-part10"));
        for wanted in [compare_body(instance, other), compare_body(other, instance)] {
            let reply = ask(&f, "/metadata/compare", "", wanted.as_bytes())?;
            assert_eq!(status(&reply)?, 400);
            assert_eq!(reply_header(&reply, "X-Ocelli-Error"), Some("not-part10"));
            assert_eq!(body(&reply)?, body(&headers)?);
        }
        Ok(())
    }

    #[test]
    fn compare_route_refuses_an_incomplete_comparison_by_name() -> Result<(), String> {
        // A is conforming, so the refusal comes from B's out-of-order data set
        // and from nothing on the A side.
        let f = fixture(8, 1024 * 1024, false)?;
        let first = f
            .viewer
            .insert_posted(compare_instance(false)?, None, None, Some(f.page))
            .ok_or("first post")?;
        let second = f
            .viewer
            .insert_posted(compare_instance(true)?, None, None, Some(f.page))
            .ok_or("second post")?;
        let wanted = compare_body(first, second);
        let reply = ask(&f, "/metadata/compare", "", wanted.as_bytes())?;
        assert_eq!(status(&reply)?, 400);
        assert_eq!(
            reply_header(&reply, "X-Ocelli-Error"),
            Some("compare-incomplete")
        );
        let text = String::from_utf8_lossy(body(&reply)?);
        assert_eq!(
            text,
            "the comparison is incomplete, so no rows are reported"
        );
        // Neither planted value, the name A^B nor the institution C, leaks.
        assert!(!text.contains("A^B") && !text.contains('C'));
        Ok(())
    }
}

#[cfg(test)]
mod waveform_route_tests {
    use super::*;
    use std::sync::atomic::Ordering;

    fn ask(viewer: &Arc<Viewer>, path: &str, extra: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|_| "synthetic listener failed")?;
        let address = listener
            .local_addr()
            .map_err(|_| "synthetic address failed")?;
        let owned = Arc::clone(viewer);
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept()?;
            handle_connection_with(stream, &owned)
        });
        let mut client = TcpStream::connect(address).map_err(|_| "synthetic connection failed")?;
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .map_err(|_| "client timeout setup failed")?;
        let headers = format!(
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
            body.len()
        );
        client
            .write_all(headers.as_bytes())
            .map_err(|_| "synthetic headers failed")?;
        client
            .write_all(body)
            .map_err(|_| "synthetic body failed")?;
        let mut reply = Vec::new();
        client
            .read_to_end(&mut reply)
            .map_err(|_| "synthetic reply failed")?;
        worker
            .join()
            .map_err(|_| "synthetic server thread failed")?
            .map_err(|_| "synthetic server failed")?;
        assert_eq!(viewer.inflight_counter().load(Ordering::Relaxed), 0);
        Ok(reply)
    }
    fn body(reply: &[u8]) -> Result<&[u8], String> {
        let offset = reply
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("reply header missing")?
            + 4;
        reply.get(offset..).ok_or("reply body missing".to_owned())
    }
    fn header(reply: &[u8], name: &str) -> Result<String, String> {
        let end = reply
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("reply header missing")?;
        let text = std::str::from_utf8(reply.get(..end).ok_or("reply header bytes")?)
            .map_err(|_| "reply header encoding")?;
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .find_map(|(key, value)| {
                key.eq_ignore_ascii_case(name)
                    .then(|| value.trim().to_owned())
            })
            .ok_or("reply field missing".to_owned())
    }
    #[track_caller]
    fn assert_status(reply: &[u8], status: u16) {
        let line = reply
            .split(|byte| *byte == b'\n')
            .next()
            .unwrap_or_default();
        assert!(
            reply.starts_with(format!("HTTP/1.1 {status} ").as_bytes()),
            "expected {status}, got {}",
            String::from_utf8_lossy(line)
        );
    }
    #[test]
    fn waveform_http_body_and_held_routes_serialize_the_same_record() -> Result<(), String> {
        for scheduled in [false, true] {
            let config = ViewerConfig {
                cache_bytes: 8 * 1024 * 1024,
            };
            let viewer = Arc::new(if scheduled {
                Viewer::server(config)
            } else {
                Viewer::new(config)
            });
            let file = crate::waveform::tests::file("II", false, false);
            let direct = ask(&viewer, "/waveform", "", &file)?;
            assert_status(&direct, 200);
            assert_eq!(header(&direct, "Content-Type")?, "application/octet-stream");
            assert_eq!(header(&direct, "X-Ocelli-Source")?, "body");
            let record = body(&direct)?;
            assert_eq!(record.get(..4), Some(b"WFM1".as_slice()));
            assert_eq!(
                record.get(
                    record
                        .len()
                        .checked_sub(16)
                        .ok_or("short waveform payload")?..
                ),
                Some([0, 0, 0, 63, 0, 0, 32, 192, 0, 0, 224, 64, 0, 0, 16, 193].as_slice())
            );
            let posted = ask(&viewer, "/file", "", &file)?;
            assert_status(&posted, 200);
            let json: serde_json::Value =
                serde_json::from_slice(body(&posted)?).map_err(|_| "synthetic inspect JSON")?;
            assert_eq!(json.get("waveform"), Some(&serde_json::Value::Bool(true)));
            let id = header(&posted, "X-Ocelli-File")?;
            let extra = format!("X-Ocelli-File: {id}\r\n");
            let held = ask(&viewer, "/waveform", &extra, &[])?;
            assert_status(&held, 200);
            assert_eq!(header(&held, "X-Ocelli-Source")?, "held");
            assert_eq!(body(&held)?, record);
            let conflict = ask(&viewer, "/waveform", &extra, &file)?;
            assert_status(&conflict, 400);
            assert_eq!(header(&conflict, "X-Ocelli-Error")?, "header");
            assert_eq!(body(&ask(&viewer, "/waveform", &extra, &[])?)?, record);
            let forgotten = ask(&viewer, "/forget", "", id.as_bytes())?;
            assert_status(&forgotten, 200);
            assert_status(&ask(&viewer, "/waveform", &extra, &[])?, 410);
            assert_eq!(body(&ask(&viewer, "/waveform", "", &file)?)?, record);
        }
        Ok(())
    }
    #[test]
    fn waveform_http_refusals_release_the_body_and_allow_valid_retry() -> Result<(), String> {
        let viewer = Arc::new(Viewer::server(ViewerConfig {
            cache_bytes: 8 * 1024 * 1024,
        }));
        let refused = ask(&viewer, "/waveform", "", b"not a Part10 file")?;
        assert_status(&refused, 400);
        assert_eq!(header(&refused, "X-Ocelli-Error")?, "waveform-record");
        let image = crate::slice(0).ok_or("synthetic image missing")?;
        let refused = ask(&viewer, "/waveform", "", &image)?;
        assert_status(&refused, 400);
        assert_eq!(header(&refused, "X-Ocelli-Error")?, "waveform-class");
        let file = crate::waveform::tests::file("II", false, false);
        assert_status(&ask(&viewer, "/waveform", "", &file)?, 200);
        Ok(())
    }
}
