//! Supplemental release measurements for the pinned F-259 JPEG companions.

use std::{error::Error, hint::black_box, time::Instant};

use ocelli_codec::{
    FrameDesc, FrameDescInput, PixelDataVr, PixelRepresentation, Registry, register_jpeg_decoders,
    register_jpegxl_decoders,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ITERATIONS: usize = 31;

struct Fixture {
    name: &'static str,
    syntax: &'static str,
    bytes: &'static [u8],
    sha256: &'static str,
}

const RGB: [Fixture; 2] = [
    Fixture {
        name: "rgb50",
        syntax: "1.2.840.10008.1.2.4.50",
        bytes: include_bytes!("../tests/fixtures/jpeg_baseline_rgb.jpg"),
        sha256: "4627a183b3a1de1f862fd599f7a7f6445cd47b13115e6a4fe15c26c1d505c946",
    },
    Fixture {
        name: "rgb111",
        syntax: "1.2.840.10008.1.2.4.111",
        bytes: include_bytes!("../tests/fixtures/jpegxl_recompression.jxl"),
        sha256: "cc6fd453a1cb46e20b7720e530aa0a3d27942dcc768787f61562607b2d32ea9a",
    },
];

const MONO: [Fixture; 2] = [
    Fixture {
        name: "mono50",
        syntax: "1.2.840.10008.1.2.4.50",
        bytes: include_bytes!("../tests/fixtures/synthetic-multigroup.jpg"),
        sha256: "c33dc934b06dfdc3b902aacc9750304d95ab8d77e49b4c91e7a1801c5f556ac1",
    },
    Fixture {
        name: "mono111",
        syntax: "1.2.840.10008.1.2.4.111",
        bytes: include_bytes!("../tests/fixtures/synthetic-multigroup.jxl"),
        sha256: "f041781eda5fc2625e9850e14b8ff6081b4b50851add5cfce60a7fea75fe9e21",
    },
];

fn measure(
    registry: &Registry,
    fixture: &Fixture,
    desc: &FrameDesc,
) -> Result<(Value, Vec<u8>), Box<dyn Error>> {
    let input_sha = format!("{:x}", Sha256::digest(fixture.bytes));
    if input_sha != fixture.sha256 {
        return Err(format!("{} fixture does not match its pin", fixture.name).into());
    }
    let decoder = registry.decoder(fixture.syntax)?;
    let mut output = vec![0; decoder.decoded_output_len(desc)];
    decoder.decode(
        black_box(fixture.bytes),
        black_box(desc),
        black_box(&mut output),
    )?;
    let expected = output.clone();
    let mut elapsed_ns = Vec::with_capacity(ITERATIONS);
    for _ in 0..ITERATIONS {
        let start = Instant::now();
        decoder.decode(
            black_box(fixture.bytes),
            black_box(desc),
            black_box(&mut output),
        )?;
        elapsed_ns.push(u64::try_from(start.elapsed().as_nanos())?);
        if output != expected {
            return Err(format!("{} differs from its warm-up", fixture.name).into());
        }
    }
    let mut ordered = elapsed_ns.clone();
    ordered.sort_unstable();
    let median_ns = ordered.get(ITERATIONS / 2).copied().ok_or("no timings")?;
    let output_sha = format!("{:x}", Sha256::digest(&output));
    Ok((
        json!({
            "case": fixture.name,
            "transfer_syntax": fixture.syntax,
            "rows": desc.rows(),
            "columns": desc.columns(),
            "bits_stored": desc.bits_stored(),
            "input_sha256": input_sha,
            "output_sha256": output_sha,
            "decoded_bytes": output.len(),
            "elapsed_ns": elapsed_ns,
            "median_ns": median_ns,
        }),
        output,
    ))
}

fn main() -> Result<(), Box<dyn Error>> {
    if cfg!(debug_assertions) {
        return Err("JPEG XL reconstruction measurements require a release build".into());
    }

    let mut registry = Registry::new();
    register_jpeg_decoders(&mut registry)?;
    register_jpegxl_decoders(&mut registry)?;
    let mut cases = Vec::new();
    for (fixtures, rows, columns, samples, photometric) in
        [(RGB, 64, 96, 3, "RGB"), (MONO, 288, 512, 1, "MONOCHROME2")]
    {
        let desc = FrameDesc::new(FrameDescInput {
            rows,
            columns,
            samples_per_pixel: samples,
            bits_allocated: 8,
            bits_stored: 8,
            high_bit: 7,
            pixel_representation: PixelRepresentation::Unsigned,
            photometric_interpretation: photometric.to_owned(),
            pixel_data_vr: PixelDataVr::Ob,
        })?;
        let [original, recompressed] = fixtures;
        let (baseline, baseline_bytes) = measure(&registry, &original, &desc)?;
        let (reconstruction, reconstruction_bytes) = measure(&registry, &recompressed, &desc)?;
        if baseline_bytes != reconstruction_bytes {
            return Err(format!("{} differs from {}", recompressed.name, original.name).into());
        }
        cases.extend([baseline, reconstruction]);
    }
    println!(
        "{}",
        json!({
            "profile": "release",
            "warmup_calls": 1,
            "measured_calls": ITERATIONS,
            "cases": cases,
        })
    );
    Ok(())
}
