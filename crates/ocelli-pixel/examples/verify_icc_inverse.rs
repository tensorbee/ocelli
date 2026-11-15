//! The F-271 instrument: the ICC PCS to sRGB inverse, measured both ways.
//!
//! Host-only, behind the `icc-instrument` feature. It derives the alternative
//! matrix at run time in `f64` from the published constants, rounds each entry
//! once to `f32`, asserts this plan's check values, then maps every AC12 row
//! of the six fixture profiles through the production route for both
//! candidates: the shipped constant through `IccProfile::parse`, the derived
//! candidate through `IccProfile::parse_with_pcs_to_srgb`, each into
//! `ColorTransform::with_icc` and `map_into`, with `with_sample_scale` for
//! the 12-bit rows. The instrument computes no product of its own and never
//! calls `tabulated`; the pre-clip linear light of the D4 judgement comes
//! from `IccTransform::linear`, the pipeline's own matrix rows behind the
//! same feature.
//!
//! The decision is the R1 rule with the round 2 amendment's D4 counted unit
//! `(profile, depth, row, channel)`: judged against colorimetric truth in
//! linear light before the clip, encoded values as a secondary column, known
//! answers voting, reported channels not voting, ties keeping the printed
//! matrix, and adoption all or nothing. Little CMS is a secondary column and
//! cannot discriminate. The instrument prints the predicted outcome and tie
//! count before measuring, the measured counts beside them, what each named
//! wrong rule would conclude, and the verdict.
//!
//! The row table is stated as data. The record's own grey code lists are not
//! recoverable (`docs/lld/pixel-pipeline.md`, the AC12 record), so the greys
//! are a reconstruction marked `reconstructed` in the table, while the
//! primaries, the white rows and table2's 12-bit code 102 are marked
//! `record-named`. The instrument asserts the record's published fingerprints
//! against its own measurement and exits non-zero if any fails: 132 native
//! triples and 264 tool references, the 84 in-gamut rows, the in-gamut
//! maximum `0.0055186096` at table2's 12-bit code 102, code 136 excluded,
//! the bounded maximum `0.3534772098` at Adobe red's green at both depths,
//! and six unbounded flags on Adobe's primaries with the largest
//! `1312.3506`, at the red channel of device green.
//!
//! The tool half runs `transicc` when the host has it (`TRANSICC` overrides
//! the path), one invocation per row and mode, the device inputs on the 0 to
//! 255 scale with 12-bit codes multiplied by 255/4095 and printed to ten
//! decimal places. Without the tool it prints the native half and records
//! that the tool half did not run, which is an observation and never a pass.
//! It writes nothing into the checkout: the only files it creates are the
//! temporary profile copies the child process reads, in a unique
//! per-invocation directory under the system temporary directory, removed
//! when the run ends, on failure paths too, so concurrent runs cannot share
//! or delete each other's inputs.
//!
//! Editions read before any figure was asserted: ICC.1:2022-05 (7.2, 7.3,
//! 10.6, 10.18, 10.31, Table 4, Annex E) and the ICC's sRGB characterisation
//! note at registry.color.org, April 2015 (A.1, A.3, A.7, B.2). DICOM PS3.3
//! C.11.15 names the profile's place as the stage 4 input. The record is the
//! AC12 comparison in `docs/lld/pixel-pipeline.md`; the retained per-row
//! table is `docs/benchmarks/f271-icc-inverse.tsv`, produced by redirecting
//! this instrument's standard output.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ocelli_core::Stored;
use ocelli_pixel::{
    ColorTransform, DecodedLayout, DecodedPhotometric, DisplayScale, IccProfile, IccTransform,
    PhotometricInterpretation, PixelDataEncoding, PlanarConfiguration, Rgb, SampleLayout,
};

/// The discriminating threshold, D4: a unit whose two candidates differ by
/// more than this is discriminating, in linear light for the vote and in
/// encoded light for the secondary column.
const THRESHOLD: f32 = 5e-5;

/// The six profiles of the AC12 record, in the order the table prints them.
const PROFILES: [&str; 6] = ["gamma1", "gamma22", "table2", "srgb_para", "swap", "adobe"];

/// The reconstructed 8-bit grey codes: nine rows per profile, white forced
/// into the list at both depths by the record's 84-row count.
const GREYS_8: [u16; 9] = [0, 5, 16, 32, 64, 128, 192, 254, 255];

/// The reconstructed 12-bit grey codes: seven rows per profile, white forced,
/// table2's 12-bit code 102 present as the record's in-gamut maximum row and
/// code 136 excluded, where the wider set's `0.0063` would otherwise be the
/// maximum.
const GREYS_12: [u16; 7] = [0, 8, 64, 102, 512, 2048, 4095];

/// The D4 restated counts per depth, linear light. The prediction the
/// instrument prints before measuring and asserts against afterwards.
const PREDICTED_LINEAR: Counts = Counts {
    discriminating: 25,
    voted: 21,
    shipped: 20,
    derived: 1,
    ties: 0,
    reported: 4,
};

/// The D4 restated encoded counts per depth: 29 encoded-discriminating units,
/// their winners judged in linear light.
const PREDICTED_ENCODED: Counts = Counts {
    discriminating: 29,
    voted: 27,
    shipped: 20,
    derived: 7,
    ties: 0,
    reported: 2,
};

/// The D4 counted-unit tallies, per depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Counts {
    discriminating: usize,
    voted: usize,
    shipped: usize,
    derived: usize,
    ties: usize,
    reported: usize,
}

/// One voted or reported unit's outcome among the two candidates, judged in
/// linear light against colorimetric truth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// The shipped constant is closer to the truth.
    Shipped,
    /// The derived candidate is closer to the truth.
    Derived,
    /// Both candidates sit at the same distance from the truth.
    Tie,
    /// The channel has no candidate-independent truth, D4.
    Reported,
}

/// The all-or-nothing adoption rule of R1 with D4's counted unit: the derived
/// candidate is adopted only if at least one unit voted and every voted unit
/// is its win. A reported channel is not a vote and never keeps the matrix on
/// its own; a tie does, and so does an empty voted set.
fn adopt_all_or_nothing(units: &[Outcome]) -> bool {
    let mut voted = 0_usize;
    for unit in units {
        if *unit == Outcome::Reported {
            continue;
        }
        voted += 1;
        if *unit != Outcome::Derived {
            return false;
        }
    }
    voted > 0
}

/// Which family a profile belongs to, which is what the truth table keys on.
#[derive(Clone, Copy)]
enum Class {
    /// The sRGB note's printed D50 colourants.
    Srgb,
    /// The printed colourants with red and green exchanged.
    Swap,
    /// The Adobe RGB 1998 D50 colourants.
    Adobe,
}

fn class_of(profile: &str) -> Class {
    match profile {
        "swap" => Class::Swap,
        "adobe" => Class::Adobe,
        _ => Class::Srgb,
    }
}

/// D4's vote: a primary row's channel's colorimetric truth in linear light.
/// `None` where the channel is reported. The identity for the sRGB-colourant
/// and swap profiles' rows; Adobe device red's green and blue are exactly
/// zero, and Adobe device red's red is reported, its pre-clip value having no
/// candidate-independent truth, being Adobe red Y over sRGB red Y, as are
/// Adobe's green and blue rows. Grey rows carry no named truth here; the
/// instrument asserts separately that no grey row discriminates.
fn truth_and_vote(class: Class, primary: usize, channel: usize) -> Option<f32> {
    let mut truth = [0.0_f32; 3];
    match class {
        Class::Srgb => {
            if let Some(cell) = truth.get_mut(primary) {
                *cell = 1.0;
            }
        }
        Class::Swap => {
            let voted_channel = match primary {
                0 => 1,
                1 => 0,
                _ => 2,
            };
            if let Some(cell) = truth.get_mut(voted_channel) {
                *cell = 1.0;
            }
        }
        // Adobe RGB 1998 shares sRGB's red chromaticity 0.64, 0.33, so
        // device red is sRGB red.
        Class::Adobe => {
            return if primary == 0 && channel != 0 {
                Some(0.0)
            } else {
                None
            };
        }
    }
    truth.get(channel).copied()
}

fn fixture_bytes(profile: &str) -> &'static [u8] {
    match profile {
        "gamma1" => include_bytes!("../tests/fixtures/icc/gamma1.icc"),
        "gamma22" => include_bytes!("../tests/fixtures/icc/gamma22.icc"),
        "table2" => include_bytes!("../tests/fixtures/icc/table2.icc"),
        "srgb_para" => include_bytes!("../tests/fixtures/icc/srgb_para.icc"),
        "swap" => include_bytes!("../tests/fixtures/icc/swap.icc"),
        _ => include_bytes!("../tests/fixtures/icc/adobe.icc"),
    }
}

/// One channel of an `Rgb`, by index: 0 red, 1 green, 2 blue.
fn rgb_channel(rgb: &Rgb, index: usize) -> f32 {
    match index {
        0 => rgb.r,
        1 => rgb.g,
        _ => rgb.b,
    }
}

fn rgb_array(rgb: &Rgb) -> [f32; 3] {
    [rgb.r, rgb.g, rgb.b]
}

/// The encoding range `2^depth - 1`, the depths the row table uses.
fn max_code(depth: u16) -> u16 {
    (1_u16 << depth) - 1
}

/// One row of the record-shaped table: a grey code or a device primary.
struct Row {
    device: [u16; 3],
    label: String,
    /// Record-named or reconstructed, printed as data.
    named: bool,
    /// The device channel this row saturates, when it is a primary row.
    primary: Option<usize>,
}

/// The record's shape: nine greys and three primaries at 8 bits, seven greys
/// and three primaries at 12 bits, 22 rows per profile.
fn rows(depth: u16) -> Vec<Row> {
    let greys: &[u16] = if depth == 8 { &GREYS_8 } else { &GREYS_12 };
    let top = max_code(depth);
    let mut rows: Vec<Row> = greys
        .iter()
        .map(|&code| Row {
            device: [code, code, code],
            label: code.to_string(),
            named: code == top,
            primary: None,
        })
        .collect();
    for index in 0..3 {
        let device = match index {
            0 => [top, 0, 0],
            1 => [0, top, 0],
            _ => [0, 0, top],
        };
        let label = match index {
            0 => "device-red",
            1 => "device-green",
            _ => "device-blue",
        };
        rows.push(Row {
            device,
            label: label.to_owned(),
            named: true,
            primary: Some(index),
        });
    }
    rows
}

/// One measured row of one candidate: the pipeline's own pre-clip linear and
/// its encoded display.
struct Measured {
    linear: [f32; 3],
    display: Rgb,
}

/// One row of the measurement, both candidates and both tool modes.
struct RowMeasurement {
    profile: &'static str,
    depth: u16,
    label: String,
    named: bool,
    primary: Option<usize>,
    shipped: Measured,
    derived: Measured,
    tool_unbounded: Option<[f64; 3]>,
    tool_bounded: Option<[f64; 3]>,
}

/// One channel's D4 outcome: whether the unit discriminates in each light,
/// and the linear winner when it does.
type ChannelJudgement = (bool, Outcome, bool, Outcome);

/// One row's D4 outcomes per channel, with the secondary encoded column.
struct Judged {
    /// The unit discriminates in linear light.
    discriminating: [bool; 3],
    /// The linear winner among voted channels, `Reported` otherwise.
    linear: [Outcome; 3],
    /// The unit discriminates in encoded light.
    encoded: [bool; 3],
    /// The linear winner of each encoded-discriminating voted channel.
    encoded_winner: [Outcome; 3],
}

fn main() {
    if let Err(error) = run() {
        eprintln!("verify_icc_inverse: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    // S4, before anything prints: the derivation's own bits are the plan's.
    let (derived, colourants) = derive_candidate();
    assert_check_values(&derived, &colourants)?;
    let arguments: Vec<String> = env::args().collect();
    let rule = match arguments.get(1).map(String::as_str) {
        Some("--rule") => arguments.get(2).cloned().unwrap_or_else(|| "r1".to_owned()),
        Some(first) => first.strip_prefix("--rule=").unwrap_or(first).to_owned(),
        None => "r1".to_owned(),
    };

    println!("# F-271, the ICC PCS to sRGB inverse measured both ways");
    println!("# Derived candidate: sRGB note A.1 primaries, A.3 chromaticity white,");
    println!("# ICC.1:2022-05 E.3 Bradford cone matrix, 7.2.16 four-decimal D50.");
    println!(
        "# Row table: greys reconstructed, primaries, whites and table2 12-bit 102 record-named."
    );
    println!(
        "# Predicted per depth, D4 restated, linear: discriminating {}, voted {}, shipped {}, derived {}, ties {}, reported {}",
        PREDICTED_LINEAR.discriminating,
        PREDICTED_LINEAR.voted,
        PREDICTED_LINEAR.shipped,
        PREDICTED_LINEAR.derived,
        PREDICTED_LINEAR.ties,
        PREDICTED_LINEAR.reported,
    );
    println!(
        "# Predicted per depth, encoded: discriminating {}, voted {}, winners judged in linear: shipped {}, derived {}, reported {}",
        PREDICTED_ENCODED.discriminating,
        PREDICTED_ENCODED.voted,
        PREDICTED_ENCODED.shipped,
        PREDICTED_ENCODED.derived,
        PREDICTED_ENCODED.reported,
    );

    let tool = probe_tool();
    match &tool {
        Some(tool) => println!("# Tool: {}", tool.banner),
        None => println!("# Tool: absent. The native half prints; the tool half did not run."),
    }

    // A unique per-invocation directory: two concurrent runs must never
    // share profile copies, and the directory is removed whether the
    // measurement passes, fails an assertion or errors early.
    let temp = write_profile_fixtures()?;
    let outcome = measure_and_report(&derived, &temp, &tool, &rule);
    let _ = fs::remove_dir_all(&temp);
    outcome
}

/// Everything the run does after the profile copies exist, so the caller can
/// clean the copies up on success and on every failure path alike.
fn measure_and_report(
    derived: &[[f32; 3]; 3],
    temp: &Path,
    tool: &Option<Tool>,
    rule: &str,
) -> Result<(), String> {
    let measured = measure_all(derived, temp, tool)?;
    assert_fingerprints(&measured, tool.is_some())?;
    let judged = judge(&measured)?;
    assert_counts(&measured, &judged)?;

    print_table(&measured, &judged)?;
    print_summary(&measured, &judged, derived, tool.is_some(), rule)?;
    Ok(())
}

/// The derivation, in `f64`, from the published constants: the A.1 primaries,
/// the A.3 chromaticity white, the Annex E linearized Bradford cone matrix
/// and the 7.2.16 four-decimal PCS D50. Returns the derived D50 colourants
/// and the candidate, each entry rounded once to `f32`.
fn derive_candidate() -> ([[f32; 3]; 3], [[f64; 3]; 3]) {
    // A.1, attributed by the note to ITU-R BT.709.
    let primaries = [(0.6400_f64, 0.3300), (0.3000, 0.6000), (0.1500, 0.0600)];
    // A.3: the chromaticity white, the record's named white. The luminance
    // weights are solved against x / y, 1 and (1 - x - y) / y.
    let white65 = [0.3127 / 0.3290, 1.0, (1.0 - 0.3127 - 0.3290) / 0.3290];
    // 7.2.16: the PCS illuminant as the four decimals print it. The encoded
    // words would move the colourants by at most 4.9e-6, measured, which is
    // why the choice is stated and not left implicit.
    let white50 = [0.9642_f64, 1.0, 0.8249];
    // Annex E, Equation E.1, the linearized Bradford cone response matrix.
    let bradford = [
        [0.8951, 0.2664, -0.1614],
        [-0.7502, 1.7135, 0.0367],
        [0.0389, -0.0685, 1.0296],
    ];

    // The RGB to XYZ matrix whose columns are the primaries in XYZ, with the
    // luminance weights solved so it maps the device white to D65.
    let chromatic = [
        [
            primaries[0].0 / primaries[0].1,
            primaries[1].0 / primaries[1].1,
            primaries[2].0 / primaries[2].1,
        ],
        [1.0, 1.0, 1.0],
        [
            (1.0 - primaries[0].0 - primaries[0].1) / primaries[0].1,
            (1.0 - primaries[1].0 - primaries[1].1) / primaries[1].1,
            (1.0 - primaries[2].0 - primaries[2].1) / primaries[2].1,
        ],
    ];
    let weights = matvec(&inv3(&chromatic), &white65);
    let m65 = [
        [
            chromatic[0][0] * weights[0],
            chromatic[0][1] * weights[1],
            chromatic[0][2] * weights[2],
        ],
        [
            chromatic[1][0] * weights[0],
            chromatic[1][1] * weights[1],
            chromatic[1][2] * weights[2],
        ],
        [
            chromatic[2][0] * weights[0],
            chromatic[2][1] * weights[1],
            chromatic[2][2] * weights[2],
        ],
    ];
    // E.2: M_adapt = M_A^-1 diag(d/s) M_A, source D65, destination D50.
    let source = matvec(&bradford, &white65);
    let destination = matvec(&bradford, &white50);
    let diagonal = [
        [destination[0] / source[0], 0.0, 0.0],
        [0.0, destination[1] / source[1], 0.0],
        [0.0, 0.0, destination[2] / source[2]],
    ];
    let adapt = matmul(&inv3(&bradford), &matmul(&diagonal, &bradford));
    let d50 = matmul(&adapt, &m65);
    let inverse = inv3(&d50);
    // The one `f64` to `f32` step of the derivation: each entry of the
    // inverse to the nearest `f32`, the rounding the constant is defined by,
    // the same one-line justification `src/icc.rs`'s own test carries.
    #[allow(clippy::cast_possible_truncation)]
    let candidate = inverse.map(|row| row.map(|value| value as f32));
    (candidate, d50)
}

/// S4: the derived `f32` bits are the plan's check values, asserted exactly,
/// and the `f64` colourants are held within an absolute `1e-9` of the
/// plan's printed values. The colourant check is an auxiliary absolute
/// `1e-9` comparison against the listed decimals, not a twelve-decimal
/// assertion. The candidate inverse is checked by exact `f32` bits, which
/// is the normative check. A reversed Bradford, colourants near `0.3904,
/// 0.2035, 0.0264`, fails the bit pattern and exits non-zero. Each `f32`
/// literal is the shortest decimal that rounds to the exact value the
/// derivation must produce, so a bit anywhere off is a mismatch. The exact
/// `f64` expansions are in the plan.
fn assert_check_values(
    candidate: &[[f32; 3]; 3],
    colourants: &[[f64; 3]; 3],
) -> Result<(), String> {
    const CHECK_INVERSE: [[f32; 3]; 3] = [
        [3.134_186_3, -1.617_209, -0.490_694_08],
        [-0.978_748_5, 1.916_130_1, 0.033_433_4],
        [0.071_963_93, -0.228_993_88, 1.405_753_7],
    ];
    const CHECK_COLOURANTS: [[f64; 3]; 3] = [
        [0.436_041_251_616, 0.385_112_910_798, 0.143_045_837_586],
        [0.222_484_540_229, 0.716_905_078_608, 0.060_610_381_162],
        [0.013_920_187_471, 0.097_067_238_697, 0.713_912_573_832],
    ];
    for (row_index, (row, check_row)) in candidate.iter().zip(CHECK_INVERSE.iter()).enumerate() {
        for (column, (value, check)) in row.iter().zip(check_row).enumerate() {
            if value.to_bits() != check.to_bits() {
                return Err(format!(
                    "check value mismatch at inverse [{row_index}][{column}]: got bits {:08x}, wanted {:08x}",
                    value.to_bits(),
                    check.to_bits(),
                ));
            }
        }
    }
    for (row_index, (row, check_row)) in colourants.iter().zip(CHECK_COLOURANTS.iter()).enumerate()
    {
        for (column, (value, check)) in row.iter().zip(check_row).enumerate() {
            if (value - check).abs() > 1e-9 {
                return Err(format!(
                    "check value mismatch at colourants [{row_index}][{column}]: got {value}, wanted {check}",
                ));
            }
        }
    }
    Ok(())
}

/// The colour route for an interleaved native RGB frame of the given depth,
/// the same construction the fixtures use.
fn resolve_route(bits: u16) -> Result<ColorTransform, String> {
    let layout = SampleLayout::new(
        3,
        PhotometricInterpretation::Rgb,
        Some(PlanarConfiguration::Interleaved),
    )
    .map_err(|error| format!("sample layout: {error:?}"))?;
    let route = ColorTransform::resolve(
        layout,
        PixelDataEncoding::Native,
        DecodedPhotometric::Preserved,
        DecodedLayout::Preserved,
        None,
    )
    .map_err(|error| format!("colour route: {error:?}"))?;
    if bits == 8 {
        return Ok(route);
    }
    let scale =
        DisplayScale::from_bits(bits).map_err(|error| format!("display scale: {error:?}"))?;
    route
        .with_sample_scale(scale)
        .map_err(|error| format!("sample scale: {error:?}"))
}

/// Parse, transform and route for one candidate at one depth. The transform
/// is returned for the linear column and moved into the route for the
/// encoded column: one parse, one product, two observations of it.
fn measure_candidate(
    bytes: &[u8],
    candidate: Option<[[f32; 3]; 3]>,
    depth: u16,
) -> Result<(IccTransform, ColorTransform), String> {
    let parsed = match candidate {
        None => IccProfile::parse(bytes),
        Some(pcs) => IccProfile::parse_with_pcs_to_srgb(bytes, pcs),
    }
    .map_err(|error| format!("fixture refuses to parse: {error:?}"))?;
    let transform = IccTransform::from(parsed);
    let route = resolve_route(depth)?.with_icc(transform.clone());
    Ok((transform, route))
}

fn map_one(route: &ColorTransform, device: [u16; 3]) -> Result<Rgb, String> {
    let source = [
        Stored(f32::from(device[0])),
        Stored(f32::from(device[1])),
        Stored(f32::from(device[2])),
    ];
    let mut destination = [Rgb::BLACK];
    route
        .map_into(&source, &mut destination, 1)
        .map_err(|error| format!("map_into: {error:?}"))?;
    Ok(destination[0])
}

/// Every row of every profile at both depths, both candidates, and the tool
/// when it is present.
fn measure_all(
    derived: &[[f32; 3]; 3],
    temp: &Path,
    tool: &Option<Tool>,
) -> Result<Vec<RowMeasurement>, String> {
    let mut out = Vec::new();
    for profile in PROFILES {
        let bytes = fixture_bytes(profile);
        for depth in [8_u16, 12] {
            let (shipped_transform, shipped_route) = measure_candidate(bytes, None, depth)?;
            let (derived_transform, derived_route) =
                measure_candidate(bytes, Some(*derived), depth)?;
            for row in rows(depth) {
                let device = Rgb {
                    r: f32::from(row.device[0]),
                    g: f32::from(row.device[1]),
                    b: f32::from(row.device[2]),
                };
                let depths = [depth, depth, depth];
                let shipped = Measured {
                    linear: shipped_transform.linear(device, depths),
                    display: map_one(&shipped_route, row.device)?,
                };
                let derived_row = Measured {
                    linear: derived_transform.linear(device, depths),
                    display: map_one(&derived_route, row.device)?,
                };
                let (tool_unbounded, tool_bounded) = match tool {
                    Some(tool) => {
                        let path = temp.join(format!("f271_{profile}.icc"));
                        (
                            Some(tool.reply(&path, &row, depth, false)?),
                            Some(tool.reply(&path, &row, depth, true)?),
                        )
                    }
                    None => (None, None),
                };
                out.push(RowMeasurement {
                    profile,
                    depth,
                    label: row.label.clone(),
                    named: row.named || (profile == "table2" && depth == 12 && row.label == "102"),
                    primary: row.primary,
                    shipped,
                    derived: derived_row,
                    tool_unbounded,
                    tool_bounded,
                });
            }
        }
    }
    Ok(out)
}

/// The D4 judgement of one channel: whether the unit discriminates in each
/// light, and the linear winner when it does. A unit can be
/// encoded-discriminating without being linear-discriminating, and D4's
/// encoded column judges its winner in linear light all the same, so the
/// truth lookup runs whenever the channel votes, whichever light
/// discriminated.
fn judge_channel(row: &RowMeasurement, channel: usize) -> Result<ChannelJudgement, String> {
    let Some(shipped_linear) = row.shipped.linear.get(channel).copied() else {
        return Ok((false, Outcome::Reported, false, Outcome::Reported));
    };
    let Some(derived_linear) = row.derived.linear.get(channel).copied() else {
        return Ok((false, Outcome::Reported, false, Outcome::Reported));
    };
    let shipped_display = rgb_channel(&row.shipped.display, channel);
    let derived_display = rgb_channel(&row.derived.display, channel);
    let difference = (shipped_linear - derived_linear).abs();
    let discriminating = difference > THRESHOLD;
    let encoded = (shipped_display - derived_display).abs() > THRESHOLD;
    let mut linear = Outcome::Reported;
    let mut encoded_winner = Outcome::Reported;
    let Some(primary) = row.primary else {
        // Grey rows carry no named truth; the record states none
        // discriminates in linear light, and this asserts it.
        if discriminating {
            return Err(format!(
                "a grey row discriminated: {} {} {} moved {difference:.3e} linear",
                row.profile, row.depth, row.label,
            ));
        }
        return Ok((false, linear, encoded, encoded_winner));
    };
    let Some(truth) = truth_and_vote(class_of(row.profile), primary, channel) else {
        return Ok((discriminating, linear, encoded, encoded_winner));
    };
    let shipped_distance = (shipped_linear - truth).abs();
    let derived_distance = (derived_linear - truth).abs();
    let outcome = if shipped_distance.to_bits() == derived_distance.to_bits() {
        Outcome::Tie
    } else if shipped_distance < derived_distance {
        Outcome::Shipped
    } else {
        Outcome::Derived
    };
    if discriminating {
        linear = outcome;
    }
    if encoded {
        encoded_winner = outcome;
    }
    Ok((discriminating, linear, encoded, encoded_winner))
}

fn judge(measured: &[RowMeasurement]) -> Result<Vec<Judged>, String> {
    let mut judged = Vec::with_capacity(measured.len());
    for row in measured {
        let mut parts = [(false, Outcome::Reported, false, Outcome::Reported); 3];
        for (channel, part) in parts.iter_mut().enumerate() {
            *part = judge_channel(row, channel)?;
        }
        judged.push(Judged {
            discriminating: [parts[0].0, parts[1].0, parts[2].0],
            linear: [parts[0].1, parts[1].1, parts[2].1],
            encoded: [parts[0].2, parts[1].2, parts[2].2],
            encoded_winner: [parts[0].3, parts[1].3, parts[2].3],
        });
    }
    Ok(judged)
}

/// The D4 counted-unit tallies of one depth, in one light.
fn counts_at(measured: &[RowMeasurement], judged: &[Judged], depth: u16, encoded: bool) -> Counts {
    let mut counts = Counts {
        discriminating: 0,
        voted: 0,
        shipped: 0,
        derived: 0,
        ties: 0,
        reported: 0,
    };
    for (row, unit) in measured.iter().zip(judged) {
        if row.depth != depth {
            continue;
        }
        let flags = if encoded {
            unit.encoded
        } else {
            unit.discriminating
        };
        let outcomes = if encoded {
            unit.encoded_winner
        } else {
            unit.linear
        };
        for (discriminates, outcome) in flags.iter().zip(outcomes.iter()) {
            if !discriminates {
                continue;
            }
            counts.discriminating += 1;
            match outcome {
                Outcome::Shipped => {
                    counts.voted += 1;
                    counts.shipped += 1;
                }
                Outcome::Derived => {
                    counts.voted += 1;
                    counts.derived += 1;
                }
                Outcome::Tie => {
                    counts.voted += 1;
                    counts.ties += 1;
                }
                Outcome::Reported => counts.reported += 1,
            }
        }
    }
    counts
}

/// The record's published fingerprints, asserted against this run's own
/// measurement. Any mismatch exits non-zero before a table is printed.
fn assert_fingerprints(measured: &[RowMeasurement], tool_ran: bool) -> Result<(), String> {
    if measured.len() != 132 {
        return Err(format!("native triples {}, wanted 132", measured.len()));
    }
    if !tool_ran {
        return Ok(());
    }
    // The 264 references across both modes, the 84 in-gamut rows, and the
    // in-gamut maximum at table2's 12-bit code 102.
    let mut references = 0_usize;
    let mut in_gamut = 0_usize;
    let mut in_gamut_max = (0.0_f64, String::new());
    for row in measured {
        let Some(unbounded) = row.tool_unbounded else {
            return Err("a row is missing its unbounded reference".to_owned());
        };
        let Some(bounded) = row.tool_bounded else {
            return Err("a row is missing its bounded reference".to_owned());
        };
        references += 2;
        if unbounded.iter().all(|value| (0.0..=255.0).contains(value)) {
            in_gamut += 1;
            let display = rgb_array(&row.shipped.display);
            for (channel, (value, bound)) in display.iter().zip(bounded.iter()).enumerate() {
                let difference = (f64::from(*value) - bound).abs();
                if difference > in_gamut_max.0 {
                    in_gamut_max = (
                        difference,
                        format!(
                            "{} {} {} channel {channel}",
                            row.profile, row.depth, row.label
                        ),
                    );
                }
            }
        }
    }
    if references != 264 {
        return Err(format!("tool references {references}, wanted 264"));
    }
    if in_gamut != 84 {
        return Err(format!("in-gamut rows {in_gamut}, wanted 84"));
    }
    if format!("{:.10}", in_gamut_max.0) != "0.0055186096"
        || in_gamut_max.1 != "table2 12 102 channel 0"
    {
        return Err(format!(
            "in-gamut maximum {} at {}, wanted 0.0055186096 at table2 12 102",
            in_gamut_max.0, in_gamut_max.1,
        ));
    }
    if GREYS_12.contains(&136) {
        return Err("code 136 is in the 12-bit grey list, the record excludes it".to_owned());
    }
    // The bounded maximum, at Adobe red's green at both depths. Pass 1 D1:
    // this is the actual global maximum over every bounded channel, its
    // value and the locations attaining it, not a presence check.
    assert_bounded_maximum(measured)?;
    // The six unbounded flags, per row triple, on Adobe's primaries, with the
    // largest at the red channel of device green.
    let mut flags: Vec<(String, usize, f64, usize)> = Vec::new();
    for row in measured {
        let Some(unbounded) = row.tool_unbounded else {
            continue;
        };
        let display = rgb_array(&row.shipped.display);
        let mut channels = 0_usize;
        let mut largest = (0.0_f64, 0_usize);
        for (channel, (value, unbounded_value)) in display.iter().zip(unbounded.iter()).enumerate()
        {
            let difference = (f64::from(*value) - unbounded_value).abs();
            if difference > 1.0 {
                channels += 1;
                if difference > largest.0 {
                    largest = (difference, channel);
                }
            }
        }
        if channels > 0 {
            flags.push((
                format!("{} {} {}", row.profile, row.depth, row.label),
                channels,
                largest.0,
                largest.1,
            ));
        }
    }
    if flags.len() != 6 {
        return Err(format!(
            "unbounded flag rows {}, wanted 6: {flags:?}",
            flags.len(),
        ));
    }
    if flags
        .iter()
        .any(|(name, _, _, _)| !name.starts_with("adobe"))
    {
        return Err(format!("unbounded flags off Adobe's primaries: {flags:?}"));
    }
    let total_channels: usize = flags.iter().map(|(_, channels, _, _)| channels).sum();
    if total_channels != 8 {
        return Err(format!(
            "unbounded flag channels {total_channels}, wanted 8"
        ));
    }
    let (largest_name, _, largest_value, largest_channel) = flags
        .iter()
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .ok_or("no unbounded flags")?;
    if format!("{largest_value:.4}") != "1312.3506"
        || !largest_name.contains("device-green")
        || *largest_channel != 0
    {
        return Err(format!(
            "largest unbounded difference {largest_value:.4} at {largest_name} channel {largest_channel}, wanted 1312.3506 at Adobe device green's red",
        ));
    }
    Ok(())
}

/// The bounded maximum fingerprint, pass 1 D1: the actual global maximum of
/// the bounded reference gap over every channel of every measured row, at
/// the record's printed precision, with the locations that attain it. A
/// check that only asserted the expected gap's presence would accept a
/// badly wrong reference table, so a larger gap anywhere, a nonfinite
/// observation, a missing expected location or an extra location at the
/// maximum is a mismatch. The permanent controls in the tests below plant
/// exactly that. Called only when the tool ran.
fn assert_bounded_maximum(measured: &[RowMeasurement]) -> Result<(), String> {
    let mut gaps: Vec<(String, f64)> = Vec::new();
    for row in measured {
        let Some(bounded) = row.tool_bounded else {
            continue;
        };
        let display = rgb_array(&row.shipped.display);
        for (channel, (value, bound)) in display.iter().zip(bounded.iter()).enumerate() {
            let difference = (f64::from(*value) - bound).abs();
            if !difference.is_finite() {
                return Err(format!(
                    "nonfinite bounded observation at {} {} {} channel {channel}",
                    row.profile, row.depth, row.label,
                ));
            }
            gaps.push((
                format!(
                    "{} {} {} channel {channel}",
                    row.profile, row.depth, row.label
                ),
                difference,
            ));
        }
    }
    let Some((_, max_difference)) = gaps.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return Err("no bounded observations to fingerprint".to_owned());
    };
    let printed_max = format!("{max_difference:.10}");
    if printed_max != "0.3534772098" {
        return Err(format!(
            "the bounded maximum is {printed_max}, wanted 0.3534772098",
        ));
    }
    let wanted = [
        "adobe 8 device-red channel 1",
        "adobe 12 device-red channel 1",
    ];
    let at_max: Vec<&str> = gaps
        .iter()
        .filter(|(_, difference)| format!("{difference:.10}") == printed_max)
        .map(|(location, _)| location.as_str())
        .collect();
    let all_expected = wanted.iter().all(|location| at_max.contains(location));
    if at_max.len() != wanted.len() || !all_expected {
        return Err(format!(
            "the bounded maximum {printed_max} sits at {at_max:?}, wanted at {wanted:?}",
        ));
    }
    Ok(())
}

/// The measured D4 counts are the restated ones, per depth, both lights.
fn assert_counts(measured: &[RowMeasurement], judged: &[Judged]) -> Result<(), String> {
    for depth in [8_u16, 12] {
        let linear = counts_at(measured, judged, depth, false);
        if linear != PREDICTED_LINEAR {
            return Err(format!(
                "measured linear counts at {depth} bits {linear:?}, wanted {PREDICTED_LINEAR:?}",
            ));
        }
        let encoded = counts_at(measured, judged, depth, true);
        if encoded != PREDICTED_ENCODED {
            return Err(format!(
                "measured encoded counts at {depth} bits {encoded:?}, wanted {PREDICTED_ENCODED:?}",
            ));
        }
    }
    Ok(())
}

/// The per-row table, one line per `(profile, depth, code)`.
fn print_table(measured: &[RowMeasurement], judged: &[Judged]) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    writeln!(
        out,
        "profile\tdepth\tcode\tnamed\tship_lin_r\tship_lin_g\tship_lin_b\tship_disp_r\tship_disp_g\tship_disp_b\tderv_lin_r\tderv_lin_g\tderv_lin_b\tderv_disp_r\tderv_disp_g\tderv_disp_b\ttool_unb_r\ttool_unb_g\ttool_unb_b\ttool_bnd_r\ttool_bnd_g\ttool_bnd_b\ttruth_r\ttruth_g\ttruth_b\tdisc_r\tdisc_g\tdisc_b\twinner_r\twinner_g\twinner_b"
    )
    .map_err(|error| error.to_string())?;
    for (row, unit) in measured.iter().zip(judged) {
        let named = if row.named {
            "record-named"
        } else {
            "reconstructed"
        };
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.profile,
            row.depth,
            row.label,
            named,
            bits(row.shipped.linear[0]),
            bits(row.shipped.linear[1]),
            bits(row.shipped.linear[2]),
            row.shipped.display.r,
            row.shipped.display.g,
            row.shipped.display.b,
            bits(row.derived.linear[0]),
            bits(row.derived.linear[1]),
            bits(row.derived.linear[2]),
            row.derived.display.r,
            row.derived.display.g,
            row.derived.display.b,
            tool_value(row.tool_unbounded, 0),
            tool_value(row.tool_unbounded, 1),
            tool_value(row.tool_unbounded, 2),
            tool_value(row.tool_bounded, 0),
            tool_value(row.tool_bounded, 1),
            tool_value(row.tool_bounded, 2),
            truth_column(row, 0),
            truth_column(row, 1),
            truth_column(row, 2),
            u8::from(unit.discriminating[0]),
            u8::from(unit.discriminating[1]),
            u8::from(unit.discriminating[2]),
            outcome_name(unit.linear[0]),
            outcome_name(unit.linear[1]),
            outcome_name(unit.linear[2]),
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The tool's printed reply at one channel, or an empty cell.
fn tool_value(reply: Option<[f64; 3]>, channel: usize) -> String {
    match reply.and_then(|values| values.get(channel).copied()) {
        Some(value) => format!("{value:.4}"),
        None => String::new(),
    }
}

/// The truth column: the voted linear truth, `reported` for a named
/// non-voting channel, empty for a grey row.
fn truth_column(row: &RowMeasurement, channel: usize) -> String {
    let Some(primary) = row.primary else {
        return String::new();
    };
    match truth_and_vote(class_of(row.profile), primary, channel) {
        Some(truth) => format!("{truth:.7}"),
        None => "reported".to_owned(),
    }
}

fn bits(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

fn outcome_name(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Shipped => "shipped",
        Outcome::Derived => "derived",
        Outcome::Tie => "tie",
        Outcome::Reported => "-",
    }
}

fn verdict(adopt: bool) -> &'static str {
    if adopt { "ADOPT" } else { "KEEP" }
}

/// The summary: per-profile counts, the per-depth D4 counts beside their
/// prediction, the grey sweep, the Adobe row, the rules, and the verdict.
fn print_summary(
    measured: &[RowMeasurement],
    judged: &[Judged],
    derived: &[[f32; 3]; 3],
    tool_ran: bool,
    rule: &str,
) -> Result<(), String> {
    let mut out = std::io::stdout().lock();
    for profile in PROFILES {
        let voted = judged
            .iter()
            .zip(measured)
            .filter(|(_, row)| row.profile == profile)
            .flat_map(|(unit, _)| unit.linear)
            .filter(|outcome| *outcome != Outcome::Reported)
            .count();
        writeln!(
            out,
            "# {profile}: 22 rows per depth pair, {voted} voted units total"
        )
        .map_err(|error| error.to_string())?;
    }
    for depth in [8_u16, 12] {
        let linear = counts_at(measured, judged, depth, false);
        writeln!(
            out,
            "# {depth}-bit linear: {} discriminating, {} voted, shipped {}, derived {}, ties {}, reported {}",
            linear.discriminating, linear.voted, linear.shipped, linear.derived, linear.ties, linear.reported,
        )
        .map_err(|error| error.to_string())?;
        let encoded = counts_at(measured, judged, depth, true);
        writeln!(
            out,
            "# {depth}-bit encoded: {} discriminating, {} voted, winners judged in linear: shipped {}, derived {}, ties {}, reported {}",
            encoded.discriminating, encoded.voted, encoded.shipped, encoded.derived, encoded.ties, encoded.reported,
        )
        .map_err(|error| error.to_string())?;
    }
    // The grey sweep: every grey code of every profile at both depths.
    let worst = grey_sweep(derived)?;
    writeln!(
        out,
        "# Grey sweep, every code of all six profiles at both depths: largest linear candidate difference {worst:.3e}, threshold {THRESHOLD:e}"
    )
    .map_err(|error| error.to_string())?;
    // The Adobe row, the recorded D14 divergence, with the derived figures.
    if let Some(row) = measured
        .iter()
        .find(|row| row.profile == "adobe" && row.depth == 8 && row.label == "device-red")
    {
        writeln!(
            out,
            "# Adobe device red, the recorded D14 divergence: shipped linear green {:+e} blue {:+e}, display {} {}; derived linear green {:+e} blue {:+e}, display {} {}",
            row.shipped.linear[1], row.shipped.linear[2],
            row.shipped.display.g, row.shipped.display.b,
            row.derived.linear[1], row.derived.linear[2],
            row.derived.display.g, row.derived.display.b,
        )
        .map_err(|error| error.to_string())?;
    }
    let linear_units: Vec<Outcome> = judged.iter().flat_map(|unit| unit.linear).collect();
    let encoded_units: Vec<Outcome> = judged
        .iter()
        .flat_map(|unit| {
            unit.encoded
                .iter()
                .zip(unit.encoded_winner)
                .filter(|(discriminates, _)| **discriminates)
                .map(|(_, winner)| winner)
        })
        .collect();
    let shipped_wins = linear_units
        .iter()
        .filter(|unit| **unit == Outcome::Shipped)
        .count();
    let derived_wins = linear_units
        .iter()
        .filter(|unit| **unit == Outcome::Derived)
        .count();
    writeln!(
        out,
        "# Rule r1 (all or nothing, linear): {}.",
        verdict(adopt_all_or_nothing(&linear_units)),
    )
    .map_err(|error| error.to_string())?;
    writeln!(
        out,
        "# Rule any-row (adopt if derived wins any voted unit): {}.",
        verdict(linear_units.contains(&Outcome::Derived)),
    )
    .map_err(|error| error.to_string())?;
    writeln!(
        out,
        "# Rule majority (adopt if derived wins more voted units): {}.",
        verdict(derived_wins > shipped_wins),
    )
    .map_err(|error| error.to_string())?;
    writeln!(
        out,
        "# Rule encoded (all or nothing over the encoded-discriminating voted units, winners judged in linear): {}.",
        verdict(adopt_all_or_nothing(&encoded_units)),
    )
    .map_err(|error| error.to_string())?;
    if tool_ran {
        writeln!(
            out,
            "# Rule lcms (adopt if derived is closer to the tool on every observed channel): {}.",
            verdict(lcms_rule(measured)),
        )
        .map_err(|error| error.to_string())?;
    }
    writeln!(
        out,
        "# Selected rule {rule}: {}.",
        verdict(named_rule(rule, &linear_units, &encoded_units)),
    )
    .map_err(|error| error.to_string())?;
    let ties = linear_units
        .iter()
        .filter(|unit| **unit == Outcome::Tie)
        .count();
    writeln!(
        out,
        "# Verdict: {}, ties {ties}. The printed matrix stays; the record is docs/lld/pixel-pipeline.md.",
        verdict(adopt_all_or_nothing(&linear_units)),
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}

/// The rule named on the command line, or r1 when the name is not one of the
/// wrong rules.
fn named_rule(rule: &str, linear: &[Outcome], encoded: &[Outcome]) -> bool {
    match rule {
        "any-row" => linear.contains(&Outcome::Derived),
        "majority" => {
            linear
                .iter()
                .filter(|unit| **unit == Outcome::Derived)
                .count()
                > linear
                    .iter()
                    .filter(|unit| **unit == Outcome::Shipped)
                    .count()
        }
        "encoded" => adopt_all_or_nothing(encoded),
        _ => adopt_all_or_nothing(linear),
    }
}

/// What adopting on Little CMS agreement alone would conclude: the rule
/// adopts only if the derived candidate is never strictly further from the
/// tool than shipped on any observed channel and is strictly closer on at
/// least one, returning `false` at the first shipped-closer channel. On the
/// retained real-tool run it prints KEEP, because shipped sits strictly
/// closer on 30 observed channels, every one of those margins below the
/// tool's `5e-5` print resolution, while derived is closer on the 89
/// remaining observed channels including every materially discriminating
/// one. Agreement therefore cannot discriminate at the measurement's own
/// resolution. This prints a wrong rule's conclusion, not the decision:
/// the selected rule stays R1 with D4's counted unit.
fn lcms_rule(measured: &[RowMeasurement]) -> bool {
    let mut any = false;
    for row in measured {
        let Some(bounded) = row.tool_bounded else {
            continue;
        };
        let shipped = rgb_array(&row.shipped.display);
        let derived = rgb_array(&row.derived.display);
        for ((shipped_value, derived_value), bounded_value) in
            shipped.iter().zip(derived.iter()).zip(bounded.iter())
        {
            let shipped_gap = (f64::from(*shipped_value) - bounded_value).abs();
            let derived_gap = (f64::from(*derived_value) - bounded_value).abs();
            if shipped_gap < derived_gap {
                return false;
            }
            if derived_gap < shipped_gap {
                any = true;
            }
        }
    }
    any
}

/// The largest linear difference between the two candidates over every grey
/// code of all six profiles at both depths, through the untabulated
/// transform. The record states no grey row discriminates; this asserts it.
fn grey_sweep(derived: &[[f32; 3]; 3]) -> Result<f32, String> {
    let mut worst = 0.0_f32;
    for profile in PROFILES {
        let bytes = fixture_bytes(profile);
        let shipped = IccTransform::from(
            IccProfile::parse(bytes).map_err(|error| format!("{profile}: {error:?}"))?,
        );
        let alternative = IccTransform::from(
            IccProfile::parse_with_pcs_to_srgb(bytes, *derived)
                .map_err(|error| format!("{profile}: {error:?}"))?,
        );
        for depth in [8_u16, 12] {
            let codes = 1_u32 << depth;
            for code in 0..codes {
                let value = f32::from(u16::try_from(code).map_err(|error| error.to_string())?);
                let device = Rgb {
                    r: value,
                    g: value,
                    b: value,
                };
                let shipped_linear = shipped.linear(device, [depth, depth, depth]);
                let alternative_linear = alternative.linear(device, [depth, depth, depth]);
                for (shipped_value, alternative_value) in
                    shipped_linear.iter().zip(alternative_linear.iter())
                {
                    worst = worst.max((shipped_value - alternative_value).abs());
                }
            }
        }
    }
    if worst > THRESHOLD {
        return Err(format!(
            "a grey row discriminates: largest linear candidate difference {worst:.3e}",
        ));
    }
    Ok(worst)
}

/// The `inv3`, `matmul` and `matvec` helpers of the derivation, in `f64`.
fn inv3(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let [a, b, c] = m[0];
    let [d, e, f] = m[1];
    let [g, h, i] = m[2];
    let determinant = a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g);
    [
        [
            (e * i - f * h) / determinant,
            (c * h - b * i) / determinant,
            (b * f - c * e) / determinant,
        ],
        [
            (f * g - d * i) / determinant,
            (a * i - c * g) / determinant,
            (c * d - a * f) / determinant,
        ],
        [
            (d * h - e * g) / determinant,
            (b * g - a * h) / determinant,
            (a * e - b * d) / determinant,
        ],
    ]
}

fn matmul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut out = [[0.0_f64; 3]; 3];
    for (out_row, a_row) in out.iter_mut().zip(a) {
        for (column, value) in out_row.iter_mut().enumerate() {
            *value = a_row
                .iter()
                .zip(b.iter().map(|row| row.get(column).copied().unwrap_or(0.0)))
                .map(|(x, y)| x * y)
                .sum();
        }
    }
    out
}

fn matvec(a: &[[f64; 3]; 3], v: &[f64; 3]) -> [f64; 3] {
    let mut out = [0.0_f64; 3];
    for (value, row) in out.iter_mut().zip(a) {
        *value = row.iter().zip(v.iter()).map(|(x, y)| x * y).sum();
    }
    out
}

/// The transicc child, resolved once and asked for its own banner.
struct Tool {
    program: String,
    banner: String,
}

fn probe_tool() -> Option<Tool> {
    let program = env::var("TRANSICC").unwrap_or_else(|_| "transicc".to_owned());
    let output = Command::new(&program).output().ok()?;
    // The banner goes to the child's stderr; stdout is the fallback.
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let banner = stderr
        .lines()
        .next()
        .or_else(|| stdout.lines().next())
        .unwrap_or("transicc")
        .to_owned();
    Some(Tool { program, banner })
}

impl Tool {
    /// One invocation: the row's device triple, the device inputs on the 0 to
    /// 255 scale, 12-bit codes multiplied by 255/4095 and printed to ten
    /// decimal places. The profile copy lives in the system temporary
    /// directory and nothing is written into the checkout.
    fn reply(
        &self,
        profile: &Path,
        row: &Row,
        depth: u16,
        bounded: bool,
    ) -> Result<[f64; 3], String> {
        let line = if depth == 8 {
            row.device
                .iter()
                .map(|code| code.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            row.device
                .iter()
                .map(|code| {
                    format!(
                        "{:.10}",
                        f64::from(*code) * 255.0 / f64::from(max_code(depth))
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut args = vec!["-t1".to_owned(), "-n".to_owned()];
        if bounded {
            args.push("-s".to_owned());
        }
        args.push("-i".to_owned());
        args.push(profile.to_string_lossy().into_owned());
        args.push("-o".to_owned());
        args.push("*sRGB".to_owned());
        let mut child = Command::new(&self.program)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("transicc: {error}"))?;
        {
            let Some(stdin) = child.stdin.as_mut() else {
                return Err("transicc has no stdin".to_owned());
            };
            stdin
                .write_all(line.as_bytes())
                .and_then(|_| stdin.write_all(b"\n"))
                .map_err(|error| format!("transicc stdin: {error}"))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| format!("transicc wait: {error}"))?;
        if !output.status.success() {
            return Err(format!("transicc exited {:?}", output.status.code()));
        }
        let replies: Vec<[f64; 3]> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let words: Vec<&str> = line.split_whitespace().collect();
                match words.as_slice() {
                    [first, second, third] => {
                        let parsed: Result<Vec<f64>, _> = [first, second, third]
                            .iter()
                            .map(|word| word.parse::<f64>())
                            .collect();
                        parsed.ok().and_then(|values| match values.as_slice() {
                            [a, b, c] => Some([*a, *b, *c]),
                            _ => None,
                        })
                    }
                    _ => None,
                }
            })
            .collect();
        if replies.len() != 1 {
            return Err(format!(
                "transicc returned {} replies for one input line",
                replies.len()
            ));
        }
        replies
            .into_iter()
            .next()
            .ok_or_else(|| "transicc returned no reply".to_owned())
    }
}

/// The temporary directory holding the profile copies the child process
/// reads: unique per invocation, created atomically, so concurrent runs
/// cannot share or delete each other's inputs. The caller owns its removal.
fn write_profile_fixtures() -> Result<PathBuf, String> {
    let temp = env::temp_dir();
    for _ in 0..8 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = temp.join(format!("f271-{}-{nanos:x}", std::process::id()));
        // create_dir, not create_dir_all: the failure when the name is
        // taken is the signal to try a fresh nonce, and it is the only
        // atomicity the name has.
        if fs::create_dir(&dir).is_ok() {
            let mut failure = None;
            for profile in PROFILES {
                if let Err(error) = fs::write(
                    dir.join(format!("f271_{profile}.icc")),
                    fixture_bytes(profile),
                ) {
                    failure = Some(format!("temp profile {profile}: {error}"));
                    break;
                }
            }
            match failure {
                // The caller never receives this directory, so the
                // constructor cleans its own partial work up before
                // returning the error.
                Some(error) => {
                    let _ = fs::remove_dir_all(&dir);
                    return Err(error);
                }
                None => return Ok(dir),
            }
        }
    }
    Err("no unique temporary directory after eight attempts".to_owned())
}

#[cfg(test)]
mod tests {
    use super::{
        Measured, Outcome, Rgb, RowMeasurement, adopt_all_or_nothing, assert_bounded_maximum,
    };

    /// AC6's truth table. Derived winning every vote adopts.
    #[test]
    fn derived_winning_every_vote_adopts() {
        assert!(adopt_all_or_nothing(&[Outcome::Derived; 21]));
    }

    /// Twenty derived votes and one shipped vote among the 21 voted units:
    /// keeps the printed matrix.
    #[test]
    fn one_shipped_vote_keeps() {
        let mut units = [Outcome::Derived; 21];
        units[20] = Outcome::Shipped;
        assert!(!adopt_all_or_nothing(&units));
    }

    /// Twenty derived votes and one tie among the 21 voted units: keeps.
    #[test]
    fn one_tie_keeps() {
        let mut units = [Outcome::Derived; 21];
        units[20] = Outcome::Tie;
        assert!(!adopt_all_or_nothing(&units));
    }

    /// No voted units: keeps, an empty voted set is not an adoption.
    #[test]
    fn no_voted_units_keep() {
        assert!(!adopt_all_or_nothing(&[Outcome::Reported; 25]));
    }

    /// Derived wins beside reported channels: adopts, reported is not a vote.
    #[test]
    fn derived_beside_reported_adopts() {
        let mut units = [Outcome::Reported; 25];
        units[0] = Outcome::Derived;
        units[1] = Outcome::Derived;
        assert!(adopt_all_or_nothing(&units));
    }

    /// One derived win alone: every vote is derived, so the rule adopts, the
    /// same all-or-nothing point the reported-channel case exercises.
    #[test]
    fn one_derived_vote_alone_adopts() {
        let mut units = [Outcome::Reported; 25];
        units[0] = Outcome::Derived;
        assert!(adopt_all_or_nothing(&units));
    }

    /// One synthetic bounded row for the D1 controls. Only `shipped.display`
    /// and `tool_bounded` reach `assert_bounded_maximum`, so the other
    /// fields are inert defaults.
    fn bounded_row(
        profile: &'static str,
        depth: u16,
        label: &str,
        display: [f32; 3],
        bounded: [f64; 3],
    ) -> RowMeasurement {
        RowMeasurement {
            profile,
            depth,
            label: label.to_owned(),
            named: true,
            primary: Some(0),
            shipped: Measured {
                linear: [0.0; 3],
                display: Rgb {
                    r: display[0],
                    g: display[1],
                    b: display[2],
                },
            },
            derived: Measured {
                linear: [0.0; 3],
                display: Rgb::BLACK,
            },
            tool_unbounded: Some(bounded),
            tool_bounded: Some(bounded),
        }
    }

    /// The recorded fingerprint: the two expected Adobe red locations, whose
    /// bounded gap is `1.0 - 0.646_522_790_2 = 0.353_477_209_8`, and nothing
    /// else at the maximum.
    fn recorded_bounded_rows() -> Vec<RowMeasurement> {
        vec![
            bounded_row(
                "adobe",
                8,
                "device-red",
                [255.0, 1.0, 0.0],
                [255.0, 0.646_522_790_2, 0.0],
            ),
            bounded_row(
                "adobe",
                12,
                "device-red",
                [255.0, 1.0, 0.0],
                [255.0, 0.646_522_790_2, 0.0],
            ),
        ]
    }

    /// The recorded fingerprint itself is accepted.
    #[test]
    fn bounded_maximum_accepts_the_recorded_fingerprint() {
        assert!(assert_bounded_maximum(&recorded_bounded_rows()).is_ok());
    }

    /// Pass 1 D1's permanent control: a larger bounded gap planted at a
    /// different primary of the same profile, with both expected Adobe red
    /// locations intact, is refused. A check that only asserted the expected
    /// gap's presence accepted this.
    #[test]
    fn bounded_maximum_rejects_a_larger_gap_at_another_primary() {
        let mut rows = recorded_bounded_rows();
        rows.push(bounded_row(
            "adobe",
            8,
            "device-green",
            [0.0, 255.0, 0.0],
            [0.0, 255.0, 100.0],
        ));
        let error = assert_bounded_maximum(&rows).unwrap_err();
        assert!(error.contains("bounded maximum"), "{error}");
    }

    /// The same control at a different profile's primary.
    #[test]
    fn bounded_maximum_rejects_a_larger_gap_at_another_profile() {
        let mut rows = recorded_bounded_rows();
        rows.push(bounded_row(
            "gamma1",
            8,
            "device-red",
            [255.0, 0.0, 0.0],
            [255.0, 0.0, 0.5],
        ));
        let error = assert_bounded_maximum(&rows).unwrap_err();
        assert!(error.contains("bounded maximum"), "{error}");
    }

    /// A nonfinite bounded observation is refused, never silently compared.
    #[test]
    fn bounded_maximum_rejects_a_nonfinite_observation() {
        let mut rows = recorded_bounded_rows();
        rows.push(bounded_row(
            "gamma1",
            8,
            "device-red",
            [255.0, 0.0, 0.0],
            [255.0, 0.0, f64::NAN],
        ));
        assert!(assert_bounded_maximum(&rows).is_err());
    }
}
