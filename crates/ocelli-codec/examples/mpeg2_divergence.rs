//! AC9's measured divergence from ffmpeg, F-242 slice B.
//!
//! Decodes all six MPEG-2 corpus clips through [`Mpeg2Session`], runs the
//! host ffmpeg over the same streams to raw planes, and records per plane
//! and per frame the largest and mean absolute difference, plus the frame
//! code read back from every frame of both decodes. H.262 Annex A does not
//! define one IDCT, so these are measured divergence, never equality: a
//! stride or plane-order defect shows as a large difference where an IDCT
//! difference is small.
//!
//! It needs the local corpus and ffmpeg. Run it with:
//!
//! ```text
//! CARGO_TARGET_DIR=<target> cargo run -p ocelli-codec \
//!   --example mpeg2_divergence -- <path to the corpus root>
//! ```
//!
//! The corpus root is the directory holding `data/video_streams`, tracked
//! `corpus` under the workspace root by default. The ffmpeg command run
//! for every clip is the corpus gold's own recorded decoder command
//! (`scripts/video_synth.py`'s `decoder_command`), `yuv420p` for all six,
//! so the MONOCHROME2 clip's row is measured against that output like
//! every other clip's. Each stream is refused unless its SHA-256 matches
//! its gold's `clip_sha256` before any decode is believed, and the run
//! fails if any frame's code does not read back as its index from both
//! decodes.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ocelli_codec::video::mpeg2::picture::Frame;
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{VideoCodec, demux};
use sha2::Digest;

/// The six corpus clips by their stream stem, colour first, the
/// MONOCHROME2 clip last.
const CLIPS: [&str; 6] = [
    "video_mpeg2_es",
    "video_mpeg2_ts",
    "video_mpeg2_es_interlaced",
    "video_mpeg2_es_fields",
    "video_mpeg2_ps",
    "video_mpeg2_es_mono2",
];

/// The ffmpeg command for one clip, the corpus gold's own recorded decoder
/// command with the clip's path in place of its bare file name.
fn ffmpeg_command(clip: &Path, pix_fmt: &str) -> Command {
    let mut command = Command::new("ffmpeg");
    command
        .args(["-hide_banner", "-loglevel", "error", "-threads", "1"])
        .arg("-i")
        .arg(clip)
        .args([
            "-map",
            "0:v:0",
            "-an",
            "-pix_fmt",
            pix_fmt,
            "-fps_mode",
            "passthrough",
            "-threads",
            "1",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    command
}

/// The command as it runs, program then arguments, for the record.
fn command_line(command: &Command) -> String {
    let mut line = command.get_program().to_string_lossy().into_owned();
    for argument in command.get_args() {
        line.push(' ');
        line.push_str(&argument.to_string_lossy());
    }
    line
}

/// The first line of `ffmpeg -version`, recorded beside the numbers.
fn ffmpeg_version() -> Result<String, String> {
    let output = Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map_err(|error| format!("ffmpeg does not run: {error}"))?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned())
}

/// Reads the documented sixteen-bit marker from a luma plane, the reader
/// the AC7 table and `generate_identity.py` describe: eight blocks in the
/// two top block rows, most significant pair first, the nearest of the
/// four flat levels 16, 89, 162 and 235 per block.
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

/// One plane's divergence from ffmpeg for one frame: the largest absolute
/// sample difference and the mean absolute difference. Every frame of
/// these clips is 720 by 576, so both numbers fit `u32` and `f64` of a
/// `u32` exactly.
fn divergence(ours: &[u8], theirs: &[u8]) -> Result<(u32, f64), String> {
    if ours.len() != theirs.len() {
        return Err(format!(
            "plane lengths differ, {} against {}",
            ours.len(),
            theirs.len()
        ));
    }
    let mut largest = 0u32;
    let mut total = 0u32;
    for (ours, theirs) in ours.iter().zip(theirs.iter()) {
        let difference = u32::from(*ours).abs_diff(u32::from(*theirs));
        largest = largest.max(difference);
        total = total
            .checked_add(difference)
            .ok_or_else(|| String::from("the plane's differences do not fit a u32"))?;
    }
    let samples = u32::try_from(ours.len())
        .map_err(|_| String::from("the plane's sample count does not fit a u32"))?;
    let mean = f64::from(total) / f64::from(samples);
    Ok((largest, mean))
}

/// One plane's running records for one clip: the overall largest, the mean
/// over all frames' samples, and the worst per-frame value of each with
/// its frame index.
#[derive(Default)]
struct PlaneRecords {
    largest: u32,
    mean_sum: f64,
    worst_frame_largest: Option<(u32, usize)>,
    worst_frame_mean: Option<(f64, usize)>,
}

impl PlaneRecords {
    /// Keeps the first frame on ties, so an all-equal plane names its
    /// first frame rather than its last.
    fn record(&mut self, frame: usize, largest: u32, mean: f64) {
        self.largest = self.largest.max(largest);
        self.mean_sum += mean;
        match self.worst_frame_largest {
            Some((worst, _)) if worst >= largest => {}
            _ => self.worst_frame_largest = Some((largest, frame)),
        }
        match self.worst_frame_mean {
            Some((worst, _)) if worst >= mean => {}
            _ => self.worst_frame_mean = Some((mean, frame)),
        }
    }

    /// Prints the plane's summary line, its per-frame record included.
    fn print(&self, name: &str, frames: usize) {
        let samples = f64::from(u32::try_from(frames).unwrap_or(1));
        let mean = self.mean_sum / samples;
        let (worst_largest, at_largest) = self.worst_frame_largest.unwrap_or((0, 0));
        let (worst_mean, at_mean) = self.worst_frame_mean.unwrap_or((0.0, 0));
        let largest_at = match self.worst_frame_largest {
            Some(_) => format!("frame {at_largest}"),
            None => String::from("no frame"),
        };
        let mean_at = match self.worst_frame_mean {
            Some(_) => format!("frame {at_mean}"),
            None => String::from("no frame"),
        };
        println!(
            "    {name}: largest {} mean {mean:.4} | worst {largest_at}: largest {worst_largest} | worst {mean_at}: mean {worst_mean:.4}",
            self.largest
        );
    }
}

/// Per clip running records for the three planes.
#[derive(Default)]
struct Records {
    y: PlaneRecords,
    cb: PlaneRecords,
    cr: PlaneRecords,
}

/// One decoded clip's session and frame count, opened from the corpus
/// stream.
fn open_session(stream: &[u8], stem: &str) -> Result<Mpeg2Session, String> {
    let table = demux(stream, VideoCodec::Mpeg2)
        .map_err(|error| format!("{stem}: the corpus stream does not demux: {error:?}"))?;
    Mpeg2Session::open(&table, stream)
        .map_err(|error| format!("{stem}: the corpus stream does not open: {error:?}"))
}

/// One decoded frame's raw byte count from the sequence's coded sizes,
/// PS3.3 C.7.6.3.1.3's three planes, 4:2:0.
fn expected_frame_bytes(session: &Mpeg2Session) -> Result<usize, String> {
    let sequence = session.sequence();
    let samples = usize::try_from(
        sequence
            .horizontal_size
            .checked_mul(sequence.vertical_size)
            .ok_or_else(|| String::from("the sequence's size overflows"))?,
    )
    .map_err(|_| String::from("the sequence's size does not fit the address size"))?;
    Ok(samples + 2 * (samples / 4))
}

/// One clip's gold, read and digest-checked against the published stream
/// before any decode is believed.
fn checked_gold(stem: &str, streams: &Path, bytes: &[u8]) -> Result<serde_json::Value, String> {
    let gold_text = std::fs::read_to_string(streams.join(format!("{stem}.gold.json")))
        .map_err(|error| format!("{stem}: the corpus gold is unreadable: {error}"))?;
    let gold: serde_json::Value = serde_json::from_str(&gold_text)
        .map_err(|error| format!("{stem}: the corpus gold does not parse: {error}"))?;
    let recorded = gold
        .get("clip_sha256")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| format!("{stem}: the corpus gold names no clip digest"))?;
    if format!("{:x}", sha2::Sha256::digest(bytes)) != recorded {
        return Err(format!(
            "{stem}: the corpus stream does not match its gold digest"
        ));
    }
    Ok(gold)
}

/// Measures one clip: the session's decode against ffmpeg's raw planes.
fn measure_clip(stem: &str, streams: &Path) -> Result<(), String> {
    let clip = streams.join(format!("{stem}.bin"));
    let bytes = std::fs::read(&clip)
        .map_err(|error| format!("{stem}: the stream is unreadable: {error}"))?;
    checked_gold(stem, streams, &bytes)?;
    // The gold's own decoder_argv asks for yuv420p on every clip, the
    // MONOCHROME2 one included, so every row compares the same three planes
    // and the mono row's figure is a decoder measurement, not a conversion
    // baseline.
    let pix_fmt = "yuv420p";
    let mut session = open_session(&bytes, stem)?;
    let frames = session.sample_count();
    let frame_bytes = expected_frame_bytes(&session)?;
    let mut command = ffmpeg_command(&clip, pix_fmt);
    println!("clip {stem}.bin ({frames} frames, pix_fmt {pix_fmt})");
    println!("  command: {}", command_line(&command));
    let mut child = command
        .spawn()
        .map_err(|error| format!("{stem}: ffmpeg does not run: {error}"))?;
    let mut raw = Vec::new();
    child
        .stdout
        .take()
        .ok_or_else(|| format!("{stem}: ffmpeg's stdout is absent"))?
        .read_to_end(&mut raw)
        .map_err(|error| format!("{stem}: ffmpeg's planes do not read: {error}"))?;
    let status = child
        .wait()
        .map_err(|error| format!("{stem}: ffmpeg does not wait: {error}"))?;
    if !status.success() {
        return Err(format!("{stem}: ffmpeg failed"));
    }
    let expected_len = match frames.checked_mul(frame_bytes) {
        Some(len) => len,
        None => {
            return Err(format!(
                "{stem}: {frames} frames of {frame_bytes} bytes do not fit the address size"
            ));
        }
    };
    if raw.len() != expected_len {
        return Err(format!(
            "{stem}: ffmpeg wrote {} bytes where {frames} frames of {frame_bytes} bytes name {expected_len}",
            raw.len()
        ));
    }
    let mut records = Records::default();
    for frame in 0..frames {
        let mut out = Frame {
            width: 0,
            height: 0,
            y: Vec::new(),
            cb: Vec::new(),
            cr: Vec::new(),
        };
        session
            .decode_to(frame, &mut out)
            .map_err(|error| format!("{stem}: sample {frame} does not decode: {error:?}"))?;
        let luma = out.y.len();
        let chroma = out.cb.len();
        let start = frame * frame_bytes;
        let theirs = raw
            .get(start..start + frame_bytes)
            .ok_or_else(|| format!("{stem}: ffmpeg wrote no frame {frame}"))?;
        let their_luma = theirs.get(..luma).ok_or_else(|| {
            format!("{stem}: ffmpeg's frame {frame} holds no luma plane of {luma} samples")
        })?;
        let their_cb = theirs
            .get(luma..luma + chroma)
            .ok_or_else(|| format!("{stem}: ffmpeg's frame {frame} holds no Cb plane"))?;
        let their_cr = theirs
            .get(luma + chroma..)
            .ok_or_else(|| format!("{stem}: ffmpeg's frame {frame} holds no Cr plane"))?;
        let our_code = identity_from_luma(&out.y, out.width)?;
        let their_code = identity_from_luma(their_luma, out.width)?;
        // AC9 reads the frame code back exactly from every frame of both
        // decodes, so a disagreement is a refusal naming the first frame
        // and side, never a silent omission from the record.
        if usize::from(our_code) != frame {
            return Err(format!(
                "{stem}: frame {frame}'s code reads {our_code} from this decoder where the frame index names {frame}"
            ));
        }
        if usize::from(their_code) != frame {
            return Err(format!(
                "{stem}: frame {frame}'s code reads {their_code} from ffmpeg where the frame index names {frame}"
            ));
        }
        let (y_largest, y_mean) = divergence(&out.y, their_luma)?;
        records.y.record(frame, y_largest, y_mean);
        let (cb_largest, cb_mean) = divergence(&out.cb, their_cb)?;
        records.cb.record(frame, cb_largest, cb_mean);
        let (cr_largest, cr_mean) = divergence(&out.cr, their_cr)?;
        records.cr.record(frame, cr_largest, cr_mean);
        println!(
            "  frame {frame} code ours {our_code} ffmpeg {their_code}: y largest {y_largest} mean {y_mean:.4} | cb largest {cb_largest} mean {cb_mean:.4} | cr largest {cr_largest} mean {cr_mean:.4}"
        );
    }
    records.y.print("y", frames);
    records.cb.print("cb", frames);
    records.cr.print("cr", frames);
    println!(
        "  codes: every frame's code read back from both decodes equals its index, {frames} of {frames}"
    );
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let corpus = match args.len() {
        1 => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../corpus"),
        2 => PathBuf::from(args.get(1).cloned().unwrap_or_default()),
        _ => {
            eprintln!(
                "usage: cargo run -p ocelli-codec --example mpeg2_divergence -- [corpus root]"
            );
            std::process::exit(2);
        }
    };
    let streams = corpus.join("data/video_streams");
    if !streams.is_dir() {
        return Err(format!(
            "no corpus streams at {}, AC9 needs corpus/data populated",
            streams.display()
        ));
    }
    println!("ffmpeg: {}", ffmpeg_version()?);
    for stem in CLIPS {
        measure_clip(stem, &streams)?;
    }
    Ok(())
}

fn main() {
    if let Err(reason) = run() {
        eprintln!("refused: {reason}");
        std::process::exit(1);
    }
}
