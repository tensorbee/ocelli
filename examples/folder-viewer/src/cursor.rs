//! `POST /cursor`: the patient-space linked cursor for stack targets.
//!
//! The geometry is `ocelli_viewport::link`: `point_on_plane` projects the
//! source page point into patient space, `nearest_slice_to_point` picks
//! the slice, `locate_on_plane` reads the projection back, and
//! `within_display_threshold` and `page_inside` decide whether the cursor
//! is drawn. This module parses the body, calls the library through
//! `ImagePoint` and writes the JSON. It computes no normal, distance or
//! intersection of its own. The behaviour is cornerstone3D 5.8.2's
//! `ReferenceCursors`: the target moves to the nearest slice before the
//! threshold and membership filters answer, as cornerstone syncs before it
//! filters (`ReferenceCursors.js:135-137` before `:275`).
//!
//! The body is ASCII lines joined by `\n`, with at most one trailing `\n`,
//! and fields separated by one space:
//!
//! ```text
//! source <cell> <uid> <plane> <x> <y>
//! point <uid> <x> <y> <z>
//! target <cell> <shown> <uid> <plane> <uid> <plane> ...
//! ```
//!
//! Exactly one `source` or `point` line comes first, then zero or more
//! `target` lines, each `<cell>` at most once and never the source's, of
//! which a `point` line has none. `source` is a stack source: `<x> <y>`
//! are page coordinates in the source image, which the route converts
//! with `ImagePoint::to_index` and `point_on_plane` into the patient
//! point. `point` is an MPR source: the patient point the volume worker
//! answered and the source residency's Frame of Reference UID, both
//! forwarded unread by the page. The page sends only text this process
//! wrote, so anything else is refused whole.

use ocelli_core::{Index, Pt, World};
use ocelli_pixel::ImagePlane;
use ocelli_viewport::link::{
    FrameOfReferenceUid, locate_on_plane, nearest_slice_to_point, page_inside, point_on_plane,
    same_frame_of_reference, within_display_threshold,
};

use crate::link::{
    CELLS, LinkRefused, Listed, SOURCE_WORD, TARGET_WORD, common_frame, listed, small_number,
};
use crate::preview::FRAME_LIST_CAP;
use crate::value::ImagePoint;

/// The fixed word of the MPR head line.
pub(crate) const POINT_WORD: &str = "point";

/// The longest number field the page writes, the longest text JavaScript's
/// `String(number)` writes for a finite `f64`: a sign, `0.`, five zeros
/// and seventeen significant digits at the fixed-notation boundary, as
/// `-0.0000010000000000000002`, which the test in `tests/preview.rs`
/// measures over the extreme values, never guessed.
pub const CURSOR_NUMBER_CHARS: usize = 25;

/// The one head line: a stack source or an MPR point.
enum Head {
    /// `source <cell> <uid> <plane> <x> <y>`.
    Stack {
        cell: usize,
        uid: Option<FrameOfReferenceUid>,
        plane: Option<ImagePlane>,
        page: ImagePoint,
    },
    /// `point <uid> <x> <y> <z>`.
    Point {
        uid: Option<FrameOfReferenceUid>,
        point: Pt<World>,
    },
}

/// One target line: the cell, the index it shows and its listed images.
struct CursorTarget {
    cell: usize,
    shown: usize,
    images: Vec<Listed>,
}

/// What one target is told.
struct CursorAnswer {
    cell: usize,
    shown: usize,
    page: Option<(f64, f64)>,
    reason: &'static str,
}

/// The reply to one `/cursor` body, as JSON.
///
/// The `point` is present only after a `source` line whose plane stands
/// and whose projection `point_on_plane` answers, written with Rust's `{}`
/// for `f64`, which prints the shortest text that parses back to the same
/// value. Targets follow in request order.
///
/// # Errors
///
/// [`LinkRefused`] for a body that does not follow the grammar above, a
/// UID that is not digits and `.` within 64 characters, a token the
/// constructors refuse, a `<cell>` past 8, equal to the source's on a
/// `source` line or repeated, a `<shown>` outside its list, or a number
/// field that is not a finite `f64` within [`CURSOR_NUMBER_CHARS`] bytes.
pub(crate) fn cursor_json(body: &[u8]) -> Result<String, LinkRefused> {
    let (head, targets) = parse(body).ok_or(LinkRefused)?;
    let (source_uid, answer_point, written_point, planeless) = match &head {
        Head::Stack {
            uid, plane, page, ..
        } => {
            let point = plane
                .as_ref()
                .and_then(|plane| point_on_plane(plane, page.to_index()).ok());
            (uid, point, point, plane.is_none())
        }
        // An MPR point is forwarded unread: the reply names no point, only
        // the targets it answers.
        Head::Point { uid, point } => (uid, Some(*point), None, false),
    };
    let mut out = String::from("{");
    if let Some(point) = written_point {
        out.push_str("\"point\":[");
        out.push_str(&format!("{},{},{}", point.x, point.y, point.z));
        out.push_str("],");
    }
    out.push_str("\"targets\":[");
    for (at, target) in targets.iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        push_answer(
            &mut out,
            &answer(source_uid.as_ref(), answer_point, planeless, target),
        );
    }
    out.push_str("]}");
    Ok(out)
}

/// The library's answer for one target.
///
/// The order is the plan's: the frame-of-reference rule first, then a
/// source with no plane, then the nearest slice, the projection, the
/// threshold rule and membership. A refusal before a slice is chosen
/// echoes the request's `<shown>`, so nothing moves across frames or on a
/// failed projection, and a threshold or membership refusal carries the
/// nearest slice, so the target scrolls even where the cursor is not
/// drawn. A `degenerate` refusal covers every [`LinkError`].
fn answer(
    source_uid: Option<&FrameOfReferenceUid>,
    point: Option<Pt<World>>,
    planeless: bool,
    target: &CursorTarget,
) -> CursorAnswer {
    let refused = |shown, reason| CursorAnswer {
        cell: target.cell,
        shown,
        page: None,
        reason,
    };
    let frame = common_frame(&target.images);
    if !same_frame_of_reference(source_uid, frame.as_ref()) {
        return refused(target.shown, "frame-of-reference");
    }
    let Some(point) = point else {
        return refused(
            target.shown,
            if planeless { "no-plane" } else { "degenerate" },
        );
    };
    let planes = target
        .images
        .iter()
        .map(|image| image.plane)
        .collect::<Vec<Option<ImagePlane>>>();
    let shown = match nearest_slice_to_point(point, &planes) {
        Ok(shown) => shown,
        Err(_) => return refused(target.shown, "degenerate"),
    };
    // `nearest_slice_to_point` answers an index into `planes`, and every
    // index it answers names a plane, so the miss below is unreachable and
    // refused as degenerate rather than panicking.
    let Some(Some(plane)) = planes.get(shown) else {
        return refused(target.shown, "degenerate");
    };
    let located = match locate_on_plane(point, plane) {
        Ok(located) => located,
        Err(_) => return refused(target.shown, "degenerate"),
    };
    if !within_display_threshold(located.distance_mm) {
        return refused(shown, "threshold");
    }
    let page = ImagePoint::from_index(Pt::<Index>::new(located.column, located.row, 0.0));
    if !page_inside(
        page.x,
        page.y,
        plane.dimensions().columns(),
        plane.dimensions().rows(),
    ) {
        return refused(shown, "outside");
    }
    CursorAnswer {
        cell: target.cell,
        shown,
        page: Some((page.x, page.y)),
        reason: "",
    }
}

fn push_answer(out: &mut String, answer: &CursorAnswer) {
    out.push_str("{\"cell\":");
    out.push_str(&answer.cell.to_string());
    out.push_str(",\"shown\":");
    out.push_str(&answer.shown.to_string());
    match answer.page {
        Some((x, y)) => out.push_str(&format!(",\"x\":{x},\"y\":{y}}}")),
        None => out.push_str(&format!(",\"refused\":\"{}\"}}", answer.reason)),
    }
}

fn parse(body: &[u8]) -> Option<(Head, Vec<CursorTarget>)> {
    let text = std::str::from_utf8(body)
        .ok()
        .filter(|text| text.is_ascii())?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    let mut lines = text.split('\n');
    let head = head_line(lines.next()?)?;
    let mut targets: Vec<CursorTarget> = Vec::new();
    for line in lines {
        let target = target_line(line)?;
        // Each cell at most once, and on a source line never the source's
        // own, so the source's cell is refused as a target rather than
        // skipped.
        if targets.iter().any(|seen| seen.cell == target.cell) {
            return None;
        }
        if matches!(&head, Head::Stack { cell, .. } if *cell == target.cell) {
            return None;
        }
        targets.push(target);
    }
    Some((head, targets))
}

/// The one head line. A `source` line reads its UID and plane through
/// `listed` and two number fields for the page point, a `point` line reads
/// its UID through the same rule against `-` and three number fields for
/// the patient point.
fn head_line(line: &str) -> Option<Head> {
    let mut fields = line.split(' ');
    match fields.next()? {
        SOURCE_WORD => {
            let cell = small_number(fields.next()?)?;
            if cell >= CELLS {
                return None;
            }
            let Listed { uid, plane } = listed(fields.next()?, fields.next()?)?;
            let x = number(fields.next()?)?;
            let y = number(fields.next()?)?;
            if fields.next().is_some() {
                return None;
            }
            Some(Head::Stack {
                cell,
                uid,
                plane,
                page: ImagePoint { x, y },
            })
        }
        POINT_WORD => {
            let uid = listed(fields.next()?, "-")?.uid;
            let x = number(fields.next()?)?;
            let y = number(fields.next()?)?;
            let z = number(fields.next()?)?;
            if fields.next().is_some() {
                return None;
            }
            Some(Head::Point {
                uid,
                point: Pt::<World>::new(x, y, z),
            })
        }
        _ => None,
    }
}

fn target_line(line: &str) -> Option<CursorTarget> {
    let mut fields = line.split(' ');
    if fields.next()? != TARGET_WORD {
        return None;
    }
    let cell = small_number(fields.next()?)?;
    let shown = small_number(fields.next()?)?;
    if cell >= CELLS {
        return None;
    }
    let mut images = Vec::new();
    while let Some(uid) = fields.next() {
        if images.len() >= FRAME_LIST_CAP {
            return None;
        }
        images.push(listed(uid, fields.next()?)?);
    }
    if shown >= images.len() {
        return None;
    }
    Some(CursorTarget {
        cell,
        shown,
        images,
    })
}

/// One number field: at most [`CURSOR_NUMBER_CHARS`] bytes, the longest
/// text JavaScript's `String(number)` writes, and a finite `f64`, because
/// Rust's parse accepts `NaN` and `inf`.
fn number(text: &str) -> Option<f64> {
    if text.len() > CURSOR_NUMBER_CHARS {
        return None;
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}
