//! AC7's native frame-code check over the MPEG-2 corpus clips, F-242
//! slice B: frame `n` requested in a shuffled order carries the embedded
//! code `n`, all `N` of `N`, for the progressive, interlaced field-picture
//! and interlaced frame-picture clips, and each clip's Part 10 wrapper
//! matches the gold's recorded `part10_sha256`.
//!
//! The clips are the `corpus/manifest.tsv` rows `synthetic/video_mpeg2_es.dcm`,
//! `video_mpeg2_ts.dcm`, `video_mpeg2_es_interlaced.dcm`,
//! `video_mpeg2_es_fields.dcm` and `video_mpeg2_ps.dcm`. The sixth MPEG-2
//! row, `video_mpeg2_es_mono2.dcm`, embeds the progressive clip's own
//! stream under the MONOCHROME2 wrapper, so its decode is already pinned by
//! the colour table here, and its photometric route is pinned through the
//! real page by `examples/folder-viewer/tests/browser/video.mjs`'s mono row
//! and natively by `examples/folder-viewer/tests/preview.rs`'s
//! `colour_server_channels_and_held_window_survive_a_refusal`, which holds
//! the preview server's one-channel reply to a MONOCHROME2 frame.
//!
//! PS3.5 8.2.5 embeds one MPEG-2 video stream in
//! each row, and each stream is published beside its gold as
//! `corpus/data/video_streams/<clip>.bin` with `<clip>.gold.json`, whose
//! `decoded_frames` names every frame's embedded code. The wrapper is
//! F-241's and the folder viewer's tested plumbing, so this table decodes
//! the published streams: frame identity is a property of
//! [`Mpeg2Session`]'s decode of the stream the row embeds, PS3.3
//! C.7.6.3.1.3's Y and Cb, Cr planes either way.
//!
//! Every expectation below comes from the tracked generators and their
//! recorded gold, never from this decoder's output. The marker's encoding
//! is `crates/ocelli-codec/tests/fixtures/video/identity/generate_identity.py`:
//! eight 16 by 16 blocks in the two top block rows, read left to right then
//! top to bottom, each carrying two bits of the sixteen-bit code most
//! significant pair first as one flat luma level, 00 to 16, 01 to 89, 10 to
//! 162 and 11 to 235, every other luma sample 128 and both chroma planes
//! 128. The interlaced clips' field pattern is `scripts/video_synth.py`'s:
//! below the marker block every even luma row sits at level 100 and every
//! odd row at level 156, mirrored in both chroma planes below their row 32,
//! and the published clip refuses its own producer if a decoded parity mean
//! leaves 12 of its level. H.262 6.3.11's top_field_first and picture
//! structure decide which field is which, so a decoder that swaps the
//! fields fails the band check even though the marker block itself reads
//! back unchanged.

use std::path::{Path, PathBuf};

use ocelli_codec::video::mpeg2::picture::Frame;
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{VideoCodec, demux};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The five colour clips, by their corpus stream stem under
/// `corpus/data/video_streams`.
const COLOUR_CLIPS: [&str; 5] = [
    "video_mpeg2_es",
    "video_mpeg2_ts",
    "video_mpeg2_es_interlaced",
    "video_mpeg2_es_fields",
    "video_mpeg2_ps",
];

/// `scripts/video_synth.py`'s interlaced source levels and the margin its
/// publication check allows a conforming quantiser.
const INTERLACE_EVEN_LEVEL: u32 = 100;
const INTERLACE_ODD_LEVEL: u32 = 156;
const INTERLACE_BAND_TOLERANCE: u32 = 12;

/// The corpus root of this worktree, `corpus` under the workspace root.
fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus")
}

/// One corpus stream with its gold, read and digest-checked. The gold
/// names the clip's own SHA-256, so a stream that no longer matches its
/// gold is refused before any decode is believed, and the manifest row's
/// Part 10 wrapper is refused unless it matches the gold's recorded
/// `part10_sha256`.
fn open_clip(stem: &str) -> Result<(Mpeg2Session, Value), String> {
    let dir = corpus_root().join("data/video_streams");
    let bytes = std::fs::read(dir.join(format!("{stem}.bin")))
        .map_err(|error| format!("{stem}: the corpus stream is unreadable: {error}"))?;
    let gold_text = std::fs::read_to_string(dir.join(format!("{stem}.gold.json")))
        .map_err(|error| format!("{stem}: the corpus gold is unreadable: {error}"))?;
    let gold: Value = serde_json::from_str(&gold_text)
        .map_err(|error| format!("{stem}: the corpus gold does not parse: {error}"))?;
    let recorded = gold
        .get("clip_sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{stem}: the corpus gold names no clip digest"))?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != recorded {
        return Err(format!(
            "{stem}: the corpus stream does not match its gold digest"
        ));
    }
    assert_part10_digest(stem, &gold)?;
    let table = demux(&bytes, VideoCodec::Mpeg2)
        .map_err(|error| format!("{stem}: the corpus stream does not demux: {error:?}"))?;
    let session = Mpeg2Session::open(&table, &bytes)
        .map_err(|error| format!("{stem}: the corpus stream does not open: {error:?}"))?;
    let frames = gold_frames(stem, &gold)?.len();
    if session.sample_count() != frames {
        return Err(format!(
            "{stem}: the session counts {} samples where the gold names {frames} frames",
            session.sample_count()
        ));
    }
    Ok((session, gold))
}

/// Reads the manifest row whose file name is the gold's `case.name` and
/// refuses unless the Part 10 wrapper at that row matches the gold's
/// recorded `part10_sha256`. This pins the link the published stream
/// claims: the `.bin` is the encapsulated Pixel Data of the manifest row's
/// `.dcm`, so a republished stream or a rewritten wrapper fails here
/// before any decode is believed.
fn assert_part10_digest(stem: &str, gold: &Value) -> Result<(), String> {
    let name = gold
        .pointer("/case/name")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{stem}: the corpus gold names no Part 10 file"))?;
    let manifest = std::fs::read_to_string(corpus_root().join("manifest.tsv"))
        .map_err(|error| format!("{stem}: the corpus manifest is unreadable: {error}"))?;
    let row = manifest
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').next().unwrap_or_default())
        .filter(|path| *path != "path")
        .find(|path| Path::new(path).file_name().is_some_and(|base| base == name))
        .ok_or_else(|| format!("{stem}: the corpus manifest holds no row for {name}"))?;
    let recorded = gold
        .get("part10_sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{stem}: the corpus gold names no Part 10 digest"))?;
    let bytes = std::fs::read(corpus_root().join("data").join(row))
        .map_err(|error| format!("{stem}: the Part 10 file {row} is unreadable: {error}"))?;
    if format!("{:x}", Sha256::digest(&bytes)) != recorded {
        return Err(format!(
            "{stem}: the Part 10 file {row} does not match its gold digest"
        ));
    }
    Ok(())
}

/// The gold's per-frame records, one per presentation position.
fn gold_frames<'a>(stem: &str, gold: &'a Value) -> Result<&'a Vec<Value>, String> {
    gold.pointer("/decoded_frames")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{stem}: the corpus gold names no decoded frames"))
}

/// The gold's embedded code for one presentation position.
fn gold_code(stem: &str, gold: &Value, sample: usize) -> Result<u64, String> {
    gold_frames(stem, gold)?
        .get(sample)
        .and_then(|entry| entry.get("identity"))
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{stem}: the gold names no code for frame {sample}"))
}

/// The corpus clip's declared scan, `interlaced-frame`, `interlaced-field`
/// or none.
fn gold_scan(gold: &Value) -> &str {
    gold.pointer("/case/scan")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// Reads the documented sixteen-bit marker from a decoded luma plane, from
/// `generate_identity.py`'s paragraph: average each of the eight code
/// blocks' central 8 by 8, pick the nearest of the four levels, assemble
/// the two-bit pairs most significant first. The reader is written from
/// that paragraph, never from this decoder's code.
fn identity_from_luma(y: &[u8], width: usize) -> Result<u16, String> {
    // The four flat levels with the two-bit pair each one carries, most
    // significant pair first in reading order.
    const PAIRS: [(u16, u32); 4] = [(0, 16), (1, 89), (2, 162), (3, 235)];
    let mut code = 0u16;
    for row in 0..2usize {
        for column in 0..4usize {
            let mut total = 0u32;
            for dy in 0..8usize {
                for dx in 0..8usize {
                    let index = (row * 16 + 4 + dy) * width + column * 16 + 4 + dx;
                    let sample = y
                        .get(index)
                        .copied()
                        .ok_or_else(|| format!("the luma plane holds no sample {index}"))?;
                    total += u32::from(sample);
                }
            }
            // 64 samples of one level sum to the level times 64, and the
            // first of equally near levels wins, the generator's own order.
            let mut best = 0u16;
            let mut best_distance = u32::MAX;
            for (pair, level) in PAIRS {
                let distance = total.abs_diff(level * 64);
                if distance < best_distance {
                    best_distance = distance;
                    best = pair;
                }
            }
            code = code * 4 + best;
        }
    }
    Ok(code)
}

/// One decoded frame's field pattern, from the corpus producer's
/// publication check: below the marker block (luma row 64, chroma row 32)
/// every even row's mean sits within the tolerance of the top-field level
/// and every odd row's of the bottom-field level. A decoder that swapped
/// the fields, or decoded one field and line-doubled it, moves a mean onto
/// the other level and fails here.
fn assert_field_bands(frame: &Frame, stem: &str, sample: usize) -> Result<(), String> {
    let planes = [
        ("y", &frame.y, frame.width, frame.height, 64usize),
        ("cb", &frame.cb, frame.width / 2, frame.height / 2, 32),
        ("cr", &frame.cr, frame.width / 2, frame.height / 2, 32),
    ];
    for (name, plane, plane_width, plane_height, band_start) in planes {
        for (parity, level) in [(0usize, INTERLACE_EVEN_LEVEL), (1, INTERLACE_ODD_LEVEL)] {
            let mut total = 0u32;
            let mut samples = 0u32;
            for row in (band_start + parity..plane_height).step_by(2) {
                samples += u32::try_from(plane_width)
                    .map_err(|_| format!("{stem}: the plane width does not fit"))?;
                total += plane
                    .iter()
                    .skip(row * plane_width)
                    .take(plane_width)
                    .map(|&value| u32::from(value))
                    .sum::<u32>();
            }
            if samples == 0 {
                return Err(format!(
                    "{stem}: sample {sample}'s {name} plane holds no {parity}-parity rows below the marker block"
                ));
            }
            let mean = total / samples;
            if mean.abs_diff(level) > INTERLACE_BAND_TOLERANCE {
                return Err(format!(
                    "{stem}: sample {sample}'s {name} plane parity {parity} means {mean} where the source names {level}"
                ));
            }
        }
    }
    Ok(())
}

/// Decodes one sample into a fresh frame for `decode_to` to fill.
fn decode(session: &mut Mpeg2Session, sample: usize, stem: &str) -> Result<Frame, String> {
    let mut out = Frame {
        width: 0,
        height: 0,
        y: Vec::new(),
        cb: Vec::new(),
        cr: Vec::new(),
    };
    session
        .decode_to(sample, &mut out)
        .map_err(|error| format!("{stem}: sample {sample} does not decode: {error:?}"))?;
    Ok(out)
}

/// Asserts one decoded sample carries the gold's code, and the interlaced
/// clips' field bands.
fn assert_sample(stem: &str, gold: &Value, sample: usize, frame: &Frame) -> Result<(), String> {
    let expected = gold_code(stem, gold, sample)?;
    let read = u64::from(identity_from_luma(&frame.y, frame.width)?);
    if read != expected {
        return Err(format!(
            "{stem}: sample {sample} shows code {read} where the gold names {expected}"
        ));
    }
    if gold_scan(gold).starts_with("interlaced") {
        assert_field_bands(frame, stem, sample)?;
    }
    Ok(())
}

/// AC7's shuffled-order clause over the five colour clips. Every frame of
/// every clip is decoded in one fixed-seed shuffled order, and each shown
/// frame carries the gold's code for it, all 60 of 60.
#[test]
#[ignore = "requires the verified local corpus through bin/ocelli.sh gate corpus"]
fn every_colour_clip_in_a_shuffled_order_shows_frame_n_with_its_embedded_code_n()
-> Result<(), String> {
    for stem in COLOUR_CLIPS {
        let (mut session, gold) = open_clip(stem)?;
        for sample in shuffled(session.sample_count()) {
            let frame = decode(&mut session, sample, stem)?;
            assert_sample(stem, &gold, sample, &frame)?;
        }
    }
    Ok(())
}

/// The browser suite's fixed-seed shuffle, `tests/browser/video.mjs`'s
/// `shuffled`, so the native table walks the corpus in an order no caller
/// uses and no session state can rely on.
fn shuffled(count: usize) -> Vec<usize> {
    let mut values: Vec<usize> = (0..count).collect();
    // The browser's state is a u32 and the mask keeps this usize arithmetic
    // to the same 32-bit wrap, so the two walks visit the same order.
    const MASK: usize = 0xFFFF_FFFF;
    let mut state: usize = 0x0241_c0de;
    for at in (1..count).rev() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223) & MASK;
        let other = state % (at + 1);
        values.swap(at, other);
    }
    values
}
