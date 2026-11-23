//! The F-279 colour region window's provider through the public
//! `region_extent_frame`. Every expected number is hand-computed from the
//! approved `.claude/plans/F-279-design.md` (AC2, N2, N3, Approach 6),
//! cornerstone 5.8.2's region tool on its CPU path, and the DICOM sections
//! each test names, never from a run of this route.
//!
//! The colour fold is Rec. 709 over the recipe's stage 4 display RGB,
//! `0.2126 r + 0.7152 g + 0.0722 b` per pixel centre, accumulated in f64,
//! the reply narrowing the two extremes to f32. For the AC2 fixture the
//! narrowing was verified independently in exact arithmetic before this
//! file was written: the f64 fold of (10, 20, 30) lands on the f32 whose
//! shortest round-trip text is `18.596`, and the fold of (200, 100, 50) on
//! `117.65`, under either association of the sum, so the tests assert
//! those literals by f32 equality.
//!
//! The fixtures are synthetic Part 10 objects built here. No binary DICOM
//! is added to the repository, and no corpus, patient metadata or pixels
//! are read.

use ocelli_folder_viewer::{PreviewError, RegionExtent, region_extent_frame};

// ---------------------------------------------------------------------------
// Builders, adapted from the Spec pattern of tests/colour.rs. Elements are
// sorted by tag before they are written.

const SOP_SECONDARY_CAPTURE: &[u8] = b"1.2.840.10008.5.1.4.1.1.7";
const NATIVE_EXPLICIT_LE: &str = "1.2.840.10008.1.2.1";

type TaggedElement = ((u16, u16), Vec<u8>);

fn ui(text: &[u8]) -> Vec<u8> {
    let mut value = text.to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(0);
    }
    value
}

fn text_pad(text: &str) -> Vec<u8> {
    let mut value = text.as_bytes().to_vec();
    if !value.len().is_multiple_of(2) {
        value.push(b' ');
    }
    value
}

fn short_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u16::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn long_le(tag: (u16, u16), vr: [u8; 2], value: &[u8]) -> Result<Vec<u8>, String> {
    if !value.len().is_multiple_of(2) {
        return Err("odd element".to_owned());
    }
    let length = u32::try_from(value.len()).map_err(|_| "element length".to_owned())?;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&tag.0.to_le_bytes());
    bytes.extend_from_slice(&tag.1.to_le_bytes());
    bytes.extend_from_slice(&vr);
    bytes.extend_from_slice(&[0, 0]);
    bytes.extend_from_slice(&length.to_le_bytes());
    bytes.extend_from_slice(value);
    Ok(bytes)
}

fn file_meta() -> Result<Vec<u8>, String> {
    // PS3.10 7.1: the file meta group is always Explicit VR Little Endian.
    let mut body = Vec::new();
    body.extend(long_le((0x0002, 0x0001), *b"OB", &[0, 1])?);
    body.extend(short_le(
        (0x0002, 0x0002),
        *b"UI",
        &ui(SOP_SECONDARY_CAPTURE),
    )?);
    body.extend(short_le((0x0002, 0x0003), *b"UI", &ui(b"2.25.1"))?);
    body.extend(short_le(
        (0x0002, 0x0010),
        *b"UI",
        &ui(NATIVE_EXPLICIT_LE.as_bytes()),
    )?);
    body.extend(short_le((0x0002, 0x0012), *b"UI", &ui(b"2.25.2"))?);
    let length = u32::try_from(body.len()).map_err(|_| "meta length".to_owned())?;
    let mut meta = short_le((0x0002, 0x0000), *b"UL", &length.to_le_bytes())?;
    meta.extend(body);
    Ok(meta)
}

fn finish_native(mut elements: Vec<TaggedElement>) -> Result<Vec<u8>, String> {
    elements.sort_by_key(|(tag, _)| *tag);
    let mut bytes = vec![0_u8; 128];
    bytes.extend_from_slice(b"DICM");
    bytes.extend(file_meta()?);
    for (_, element) in elements {
        bytes.extend(element);
    }
    Ok(bytes)
}

/// A native 8-bit interleaved RGB frame whose every column of row `r`
/// repeats `row_rgb[r]`, PS3.3 C.7.6.3.1.3. Planar Configuration 0 is
/// required for three samples. `noise` adds Window Center 40, Window Width
/// 400 and Rescale 1 / -1024, which the fold must ignore.
fn rgb_file(
    rows: u16,
    columns: u16,
    row_rgb: &[[u8; 3]],
    noise: bool,
    profile: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    if u32::from(rows) != u32::try_from(row_rgb.len()).map_err(|_| "row count".to_owned())? {
        return Err("row_rgb does not name every row".to_owned());
    }
    let mut pixels = Vec::new();
    for triple in row_rgb {
        for _ in 0..columns {
            pixels.extend_from_slice(triple);
        }
    }
    let mut elements: Vec<TaggedElement> = vec![
        (
            (0x0008, 0x0016),
            short_le((0x0008, 0x0016), *b"UI", &ui(SOP_SECONDARY_CAPTURE))?,
        ),
        (
            (0x0008, 0x0060),
            short_le((0x0008, 0x0060), *b"CS", &text_pad("OT"))?,
        ),
        (
            (0x0028, 0x0002),
            short_le((0x0028, 0x0002), *b"US", &3_u16.to_le_bytes())?,
        ),
        (
            (0x0028, 0x0004),
            short_le((0x0028, 0x0004), *b"CS", &text_pad("RGB"))?,
        ),
        (
            (0x0028, 0x0006),
            short_le((0x0028, 0x0006), *b"US", &0_u16.to_le_bytes())?,
        ),
        (
            (0x0028, 0x0010),
            short_le((0x0028, 0x0010), *b"US", &rows.to_le_bytes())?,
        ),
        (
            (0x0028, 0x0011),
            short_le((0x0028, 0x0011), *b"US", &columns.to_le_bytes())?,
        ),
    ];
    for (tag, value) in [
        ((0x0028, 0x0100), 8_u16),
        ((0x0028, 0x0101), 8),
        ((0x0028, 0x0102), 7),
        ((0x0028, 0x0103), 0),
    ] {
        elements.push((tag, short_le(tag, *b"US", &value.to_le_bytes())?));
    }
    if noise {
        elements.push((
            (0x0028, 0x1050),
            short_le((0x0028, 0x1050), *b"DS", &text_pad("40"))?,
        ));
        elements.push((
            (0x0028, 0x1051),
            short_le((0x0028, 0x1051), *b"DS", &text_pad("400"))?,
        ));
        elements.push((
            (0x0028, 0x1052),
            short_le((0x0028, 0x1052), *b"DS", &text_pad("-1024"))?,
        ));
        elements.push((
            (0x0028, 0x1053),
            short_le((0x0028, 0x1053), *b"DS", &text_pad("1"))?,
        ));
    }
    if let Some(profile) = profile {
        elements.push((
            (0x0028, 0x2000),
            long_le((0x0028, 0x2000), *b"OB", profile)?,
        ));
    }
    elements.push((
        (0x7FE0, 0x0010),
        long_le((0x7FE0, 0x0010), *b"OB", &pixels)?,
    ));
    finish_native(elements)
}

/// A native 8-bit one-sample MONOCHROME2 frame, `stored` row-major.
fn mono_file(rows: u16, columns: u16, stored: &[u8]) -> Result<Vec<u8>, String> {
    let count = u32::from(rows) * u32::from(columns);
    if count != u32::try_from(stored.len()).map_err(|_| "sample count".to_owned())? {
        return Err("stored does not fill the grid".to_owned());
    }
    let mut elements: Vec<TaggedElement> = vec![
        (
            (0x0008, 0x0016),
            short_le((0x0008, 0x0016), *b"UI", &ui(SOP_SECONDARY_CAPTURE))?,
        ),
        (
            (0x0008, 0x0060),
            short_le((0x0008, 0x0060), *b"CS", &text_pad("OT"))?,
        ),
        (
            (0x0028, 0x0002),
            short_le((0x0028, 0x0002), *b"US", &1_u16.to_le_bytes())?,
        ),
        (
            (0x0028, 0x0004),
            short_le((0x0028, 0x0004), *b"CS", &text_pad("MONOCHROME2"))?,
        ),
        (
            (0x0028, 0x0010),
            short_le((0x0028, 0x0010), *b"US", &rows.to_le_bytes())?,
        ),
        (
            (0x0028, 0x0011),
            short_le((0x0028, 0x0011), *b"US", &columns.to_le_bytes())?,
        ),
    ];
    for (tag, value) in [
        ((0x0028, 0x0100), 8_u16),
        ((0x0028, 0x0101), 8),
        ((0x0028, 0x0102), 7),
        ((0x0028, 0x0103), 0),
    ] {
        elements.push((tag, short_le(tag, *b"US", &value.to_le_bytes())?));
    }
    elements.push(((0x7FE0, 0x0010), long_le((0x7FE0, 0x0010), *b"OB", stored)?));
    finish_native(elements)
}

/// The AC2 rgb-region grid: 2 by 2, row 0 is (10, 20, 30) twice and row 1
/// is (200, 100, 50) twice.
fn ac2_grid() -> Result<Vec<u8>, String> {
    rgb_file(2, 2, &[[10, 20, 30], [200, 100, 50]], false, None)
}

fn extent(file: &[u8], rect: [f64; 4], name: &str) -> Result<RegionExtent, String> {
    region_extent_frame(file, 0, rect)
        .map_err(|error| format!("{name}: refused with {}", error.code()))
}

fn region_refused(file: &[u8], rect: [f64; 4], name: &str) -> Result<(), String> {
    match region_extent_frame(file, 0, rect) {
        Err(PreviewError::Region) => Ok(()),
        Err(error) => Err(format!("{name}: refused with {}", error.code())),
        Ok(found) => Err(format!("{name}: answered {found:?}")),
    }
}

fn same(found: RegionExtent, want: RegionExtent, name: &str) -> Result<(), String> {
    if found == want {
        Ok(())
    } else {
        Err(format!("{name}: {found:?}, wanted {want:?}"))
    }
}

/// The whole-image page rectangle over a 2 by 2 grid.
const WHOLE: [f64; 4] = [0.5, 0.5, 2.5, 2.5];

#[test]
fn the_whole_rgb_region_replies_the_hand_luminance_extrema() -> Result<(), String> {
    // AC2. Per-pixel luminance with the Rec. 709 weights the plan pins:
    //   0.2126 * 10 + 0.7152 * 20 + 0.0722 * 30 = 2.126 + 14.304 + 2.166
    //     = 18.596
    //   0.2126 * 200 + 0.7152 * 100 + 0.0722 * 50 = 42.52 + 71.52 + 3.61
    //     = 117.65
    // The closed page rectangle (0.5, 0.5) to (2.5, 2.5) is the index
    // rectangle (0, 0) to (2, 2), clipped to the 2 by 2 grid, so all four
    // centres are inside and the count is 4. An unweighted channel mean, a
    // Rec. 601 fold (19.14 and 128.02 here), or a per-channel window each
    // name different numbers.
    let file = ac2_grid()?;
    let want = RegionExtent {
        min: 18.596,
        max: 117.65,
        count: 4,
    };
    same(extent(&file, WHOLE, "whole")?, want, "whole")?;
    // The corners are sorted, so the reversed drag is the same rectangle.
    same(
        extent(&file, [2.5, 2.5, 0.5, 0.5], "reversed")?,
        want,
        "reversed",
    )
}

#[test]
fn a_clipped_rectangle_keeps_only_the_contained_centres() -> Result<(), String> {
    // The clip and containment are the shared checked_region walk's, so a
    // colour rectangle behaves like the monochrome one at its edges.
    let file = ac2_grid()?;
    // Page (-3.5, -3.5) to (0.5, 0.5) is the index rectangle (-4, -4) to
    // (0, 0): exactly one centre, (0, 0), whose luminance is 18.596.
    same(
        extent(&file, [-3.5, -3.5, 0.5, 0.5], "one centre")?,
        RegionExtent {
            min: 18.596,
            max: 18.596,
            count: 1,
        },
        "one centre",
    )?;
    // Page (0.5, 1.5) to (2.5, 2.5) is the index rectangle (0, 1) to (2, 2),
    // clipped to row 1: two centres of row 1, each 117.65.
    same(
        extent(&file, [0.5, 1.5, 2.5, 2.5], "bottom row")?,
        RegionExtent {
            min: 117.65,
            max: 117.65,
            count: 2,
        },
        "bottom row",
    )
}

#[test]
fn outside_and_centreless_colour_regions_refuse_with_region() -> Result<(), String> {
    // N3: zero contained centres is the same named Region refusal the
    // monochrome arm makes. Off the image entirely, no bounds exist.
    // Inside one pixel's cell without reaching its centre at page
    // (0.5, 0.5), the closed rectangle holds no centre.
    let file = ac2_grid()?;
    region_refused(&file, [-5.0, -5.0, -1.0, -1.0], "off the image")?;
    region_refused(&file, [0.6, 0.6, 0.9, 0.9], "no centre")
}

#[test]
fn monochrome_regions_keep_modality_extrema() -> Result<(), String> {
    // The monochrome arm is unchanged. Its extremes are stage 1 modality
    // values (PS3.3 C.11.1, the identity here, no rescale in the file), not
    // a luminance fold: stored 10, 20, 30, 40 gives min 10 and max 40,
    // which no luminance of a one-sample frame names. The clip policy is
    // the same one-centre rectangle the colour rows use.
    let file = mono_file(2, 2, &[10, 20, 30, 40])?;
    same(
        extent(&file, WHOLE, "mono whole")?,
        RegionExtent {
            min: 10.0,
            max: 40.0,
            count: 4,
        },
        "mono whole",
    )?;
    same(
        extent(&file, [-3.5, -3.5, 0.5, 0.5], "mono one centre")?,
        RegionExtent {
            min: 10.0,
            max: 10.0,
            count: 1,
        },
        "mono one centre",
    )
}

#[test]
fn the_extremes_accumulate_across_bands() -> Result<(), String> {
    // 40,000 columns makes the band step one row, 65,536 / 40,000 = 1, so a
    // three-row walk crosses two band boundaries. Row 0 has the minimum,
    // row 1 the maximum, and the final row's neutral RGB has luminance50.
    // Resetting either extreme in the final band therefore replies wrong.
    // The count is
    // 3 * 40,000 = 120,000 centres, inside the 4096 * 4096 region cap.
    let file = rgb_file(
        3,
        40_000,
        &[[10, 20, 30], [200, 100, 50], [50, 50, 50]],
        false,
        None,
    )?;
    same(
        extent(&file, [0.5, 0.5, 40_000.5, 3.5], "bands")?,
        RegionExtent {
            min: 18.596,
            max: 117.65,
            count: 120_000,
        },
        "bands",
    )
}

#[test]
fn window_and_rescale_noise_do_not_enter_the_colour_extrema() -> Result<(), String> {
    // The fold reads the colour recipe's display RGB. D-29's project
    // policy excludes the monochrome modality and VOI transforms here.
    // Window Center 40, Window Width 400
    // and Rescale 1 / -1024 riding in the data set must leave the reply
    // unchanged. Rescale would move stored 10 to -1014 and no hand value
    // would survive if either entered the fold.
    let noisy = rgb_file(2, 2, &[[10, 20, 30], [200, 100, 50]], true, None)?;
    same(
        extent(&noisy, WHOLE, "noisy")?,
        RegionExtent {
            min: 18.596,
            max: 117.65,
            count: 4,
        },
        "noisy",
    )
}

#[test]
fn a_present_but_unapplied_icc_profile_keeps_device_rgb_luminance() -> Result<(), String> {
    // D-30's three-way status: a profile outside the applied subset is
    // named and the colour stage keeps device RGB. The region fold reads
    // the same stage 4 output the draw path uses, so a present-but-malformed
    // (0028,2000) element must neither refuse the region nor move the
    // extrema off the device RGB hand values.
    let file = rgb_file(2, 2, &[[10, 20, 30], [200, 100, 50]], false, Some(&[0; 16]))?;
    same(
        extent(&file, WHOLE, "icc present")?,
        RegionExtent {
            min: 18.596,
            max: 117.65,
            count: 4,
        },
        "icc present",
    )
}

#[test]
fn an_applied_icc_profile_reaches_the_region_fold() -> Result<(), String> {
    // Existing F240 gamma1 sRGB fixture. ICC.1:2022 Table7 and IEC61966-2-1
    // give neutral5 ->38.2513 and64 ->137.2066. These integer intervals
    // test profile routing. Existing pixel ICC tests own precise arithmetic.
    // Device RGB without the profile would instead have extrema5 and64.
    let profile = include_bytes!("fixtures/icc_gamma1.icc");
    let file = rgb_file(2, 2, &[[5, 5, 5], [64, 64, 64]], false, Some(profile))?;
    let found = extent(&file, WHOLE, "applied icc")?;
    assert_eq!(found.count, 4);
    assert_eq!(found.min.floor().to_bits(), 38.0_f32.to_bits());
    assert_eq!(found.max.floor().to_bits(), 137.0_f32.to_bits());
    Ok(())
}

fn palette_file(wide: bool) -> Result<Vec<u8>, String> {
    let mut elements: Vec<TaggedElement> = vec![
        (
            (8, 0x16),
            short_le((8, 0x16), *b"UI", &ui(SOP_SECONDARY_CAPTURE))?,
        ),
        ((8, 0x60), short_le((8, 0x60), *b"CS", &text_pad("OT"))?),
        (
            (0x28, 4),
            short_le((0x28, 4), *b"CS", &text_pad("PALETTE COLOR"))?,
        ),
    ];
    for (tag, value) in [
        (2, 1_u16),
        (0x10, 2),
        (0x11, 2),
        (0x100, 8),
        (0x101, 8),
        (0x102, 7),
        (0x103, 0),
    ] {
        elements.push((
            (0x28, tag),
            short_le((0x28, tag), *b"US", &value.to_le_bytes())?,
        ));
    }
    let descriptor: Vec<u8> = [2_u16, 0, 16]
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    for tag in [0x1101, 0x1102, 0x1103] {
        elements.push(((0x28, tag), short_le((0x28, tag), *b"US", &descriptor)?));
    }
    for (tag, channel) in [
        (0x1201, [10_u16, 200]),
        (0x1202, [20, 100]),
        (0x1203, [30, 50]),
    ] {
        let bytes: Vec<u8> = channel
            .into_iter()
            .map(|value| if wide { value << 8 } else { value })
            .flat_map(u16::to_le_bytes)
            .collect();
        elements.push(((0x28, tag), long_le((0x28, tag), *b"OW", &bytes)?));
    }
    elements.push((
        (0x7fe0, 0x10),
        long_le((0x7fe0, 0x10), *b"OB", &[0, 0, 1, 1])?,
    ));
    finish_native(elements)
}

#[test]
fn palette_regions_fold_display_rgb_after_both_declared_depth_readings() -> Result<(), String> {
    // PS3.3 C.7.6.3.1.6 and the approved R1 rule. Low entries in a
    // declared16-bit table are read as8. Wide entries shifted left8 are
    // read16 then shifted right8. Both yield the AC2 RGB triples exactly.
    // Folding the stored indices0/1 instead would give extrema0/1.
    for wide in [false, true] {
        let file = palette_file(wide)?;
        same(
            extent(&file, WHOLE, "palette")?,
            RegionExtent {
                min: 18.596,
                max: 117.65,
                count: 4,
            },
            "palette",
        )?;
    }
    Ok(())
}
