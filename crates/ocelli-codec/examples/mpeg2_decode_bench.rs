//! F-242 native acquisition. The prepared transport stream is digest-checked.
//! Verification and timing are different process invocations. The runner
//! releases timing only after the owned process sampler is ready.

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::time::Instant;

use ocelli_codec::video::mpeg2::picture::{Frame, Level};
use ocelli_codec::video::mpeg2::session::Mpeg2Session;
use ocelli_codec::video::{SampleTable, VideoCodec, VideoContainer, demux};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[path = "support/mpeg2_identity.rs"]
mod mpeg2_identity;
use mpeg2_identity::identity_from_luma;

const FRAMES: usize = 300;
const GROUP: usize = 30;

#[derive(Clone, Copy)]
struct Workload {
    width: u32,
    height: u32,
    rate: u32,
    level: Level,
}

fn workload(id: &str) -> Result<Workload, String> {
    match id {
        "sd" => Ok(Workload {
            width: 720,
            height: 576,
            rate: 25,
            level: Level::Main,
        }),
        "hd" => Ok(Workload {
            width: 1920,
            height: 1080,
            rate: 30,
            level: Level::High,
        }),
        _ => Err("unknown MPEG-2 benchmark workload".to_owned()),
    }
}

fn empty_frame() -> Frame {
    Frame {
        width: 0,
        height: 0,
        y: Vec::new(),
        cb: Vec::new(),
        cr: Vec::new(),
    }
}

fn open(table: &SampleTable, stream: &[u8], expected: Workload) -> Result<Mpeg2Session, String> {
    let session =
        Mpeg2Session::open(table, stream).map_err(|error| format!("MPEG-2 open: {error:?}"))?;
    let sequence = session.sequence();
    if session.sample_count() != FRAMES
        || sequence.horizontal_size != expected.width
        || sequence.vertical_size != expected.height
        || sequence.level != expected.level
        || !sequence.progressive
    {
        return Err("MPEG-2 session does not match the declared workload".to_owned());
    }
    Ok(session)
}

fn qualify_table(table: &SampleTable, expected: Workload) -> Result<Vec<usize>, String> {
    let samples = table.samples();
    if table.container() != VideoContainer::MpegTs || samples.len() != FRAMES {
        return Err("MPEG-2 benchmark requires the complete transport stream".to_owned());
    }
    let clock = table
        .timescale()
        .map(std::num::NonZeroU32::get)
        .ok_or_else(|| "MPEG-2 benchmark stream has no presentation clock".to_owned())?;
    let exact_step = i64::from(clock / expected.rate);
    let has_reordering = samples
        .iter()
        .enumerate()
        .any(|(index, sample)| index != sample.decode_index);
    if clock % expected.rate != 0
        || !has_reordering
        || samples.windows(2).any(|pair| {
            pair.first()
                .zip(pair.last())
                .is_none_or(|(a, b)| b.pts.checked_sub(a.pts) != Some(exact_step))
        })
    {
        return Err(
            "MPEG-2 benchmark presentation cadence or reordering does not match".to_owned(),
        );
    }
    let keys: Vec<_> = samples
        .iter()
        .enumerate()
        .filter_map(|(index, sample)| sample.random_access.then_some(index))
        .collect();
    if !keys.iter().copied().eq((0..FRAMES).step_by(GROUP)) {
        return Err("MPEG-2 sample table has different GOP starts".to_owned());
    }
    Ok(keys)
}

fn decode(session: &mut Mpeg2Session, index: usize, frame: &mut Frame) -> Result<(), String> {
    session
        .decode_to(index, frame)
        .map_err(|error| format!("MPEG-2 frame {index}: {error:?}"))
}

fn verify_identity(frame: &Frame, index: usize) -> Result<u16, String> {
    // A black empty frame would otherwise appear to encode identity zero.
    let neutral = frame
        .width
        .checked_mul(48)
        .and_then(|start| start.checked_add(48))
        .and_then(|offset| frame.y.get(offset));
    if !neutral.is_some_and(|level| (112..=144).contains(level)) {
        return Err(format!(
            "MPEG-2 frame {index} has no neutral identity patch"
        ));
    }
    let observed = identity_from_luma(&frame.y, frame.width)?;
    if usize::from(observed) != index {
        return Err(format!(
            "MPEG-2 requested frame {index} displayed {observed}"
        ));
    }
    Ok(observed)
}

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

fn timing(
    mut session: Mpeg2Session,
    table: &SampleTable,
    stream: &[u8],
    expected: Workload,
) -> Result<Value, String> {
    let mut frame = empty_frame();
    let start = Instant::now();
    for index in 0..FRAMES {
        decode(&mut session, index, &mut frame)?;
    }
    let clip_ms = elapsed_ms(start);
    drop(frame);
    drop(session);
    let mut seeks = open(table, stream, expected)?;
    let mut state = 0x241_u32;
    let mut random = Vec::with_capacity(50);
    let mut frame = empty_frame();
    for _ in 0..50 {
        // Same seeded sequence as F-241's videoSeekIndices.
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let index = usize::try_from(state % 300).map_err(|error| error.to_string())?;
        let start = Instant::now();
        decode(&mut seeks, index, &mut frame)?;
        let seek_ms = elapsed_ms(start);
        let observed = verify_identity(&frame, index)?;
        random.push(json!({ "requested": index, "observed": observed, "elapsed_ms": seek_ms }));
    }
    Ok(json!({ "clip_ms": clip_ms, "frames": FRAMES, "seeks": random }))
}

fn wait_for_sampler() -> Result<(), String> {
    let mut command = [0];
    io::stdin()
        .read_exact(&mut command)
        .map_err(|error| error.to_string())?;
    if command != *b"\n" {
        return Err("MPEG-2 benchmark expected sampler acknowledgement".to_owned());
    }
    Ok(())
}

fn publish(record: &Value) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    writeln!(stdout, "{record}")
        .and_then(|()| stdout.flush())
        .map_err(|error| error.to_string())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [mode, id, path, sha256] = args.as_slice() else {
        return Err("use mpeg2_decode_bench verify|measure sd|hd STREAM SHA256".to_owned());
    };
    let expected = workload(id)?;
    let stream = fs::read(path).map_err(|_| "cannot read MPEG-2 benchmark stream".to_owned())?;
    let observed_digest = format!("{:x}", Sha256::digest(&stream));
    if observed_digest != *sha256 {
        return Err("MPEG-2 benchmark stream does not match its qualified digest".to_owned());
    }
    let table =
        demux(&stream, VideoCodec::Mpeg2).map_err(|error| format!("MPEG-2 demux: {error:?}"))?;
    let keys = qualify_table(&table, expected)?;
    let mut session = open(&table, &stream, expected)?;
    match mode.as_str() {
        "verify" => {
            let mut frame = empty_frame();
            let mut identities = Vec::with_capacity(FRAMES);
            for index in 0..FRAMES {
                decode(&mut session, index, &mut frame)?;
                identities.push(verify_identity(&frame, index)?);
            }
            publish(&json!({ "sha256": observed_digest, "keys": keys, "identities": identities }))
        }
        "measure" => {
            publish(&json!({ "ready": true, "sha256": observed_digest }))?;
            wait_for_sampler()?;
            let clock = Instant::now();
            let result = timing(session, &table, &stream, expected)?;
            publish(
                &json!({ "sha256": observed_digest, "result": result, "window_ms": elapsed_ms(clock) }),
            )?;
            wait_for_sampler()
        }
        _ => Err("unknown MPEG-2 benchmark mode".to_owned()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
