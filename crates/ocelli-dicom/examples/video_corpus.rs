//! Host-only synthetic corpus extraction. No image decoder or runtime measurements.
use ocelli_codec::video::{VideoCodec, codec_for_transfer_syntax, demux};
use ocelli_dicom::{ParseLimits, Tag, parse_part10_with_limits, prepare_parsed_video_instance};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};
const CAP: usize = 64 * 1024 * 1024;
const CASES: &str = include_str!("../../../scripts/video_corpus_cases.json");
fn extract(case_name: &str, root: &Path, stream_out: &Path, facts_out: &Path) -> Result<(), ()> {
    let definitions: Value = serde_json::from_str(CASES).map_err(|_| ())?;
    let case = definitions
        .get("cases")
        .ok_or(())?
        .as_array()
        .ok_or(())?
        .iter()
        .find(|case| case["name"].as_str() == Some(case_name))
        .ok_or(())?;
    let file = fs::File::open(root.join("synthetic").join(case_name)).map_err(|_| ())?;
    if file.metadata().map_err(|_| ())?.len() > u64::try_from(CAP).map_err(|_| ())? {
        return Err(());
    }
    let mut bytes = Vec::new();
    file.take(u64::try_from(CAP + 1).map_err(|_| ())?)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > CAP {
        return Err(());
    }
    let parsed = parse_part10_with_limits(
        &bytes,
        &ParseLimits {
            decoded_dataset_max: CAP,
        },
    )
    .map_err(|_| ())?;
    for (tag, key) in [
        (Tag(0x0008, 0x0016), "sopClass"),
        (Tag(0x0008, 0x0060), "modality"),
    ] {
        let actual = parsed
            .object()
            .get(tag)
            .ok_or(())?
            .to_str()
            .map_err(|_| ())?;
        if Some(actual.trim()) != case[key].as_str() {
            return Err(());
        }
    }
    let high_bit = parsed
        .object()
        .get(Tag(0x0028, 0x0102))
        .ok_or(())?
        .to_int::<u16>()
        .map_err(|_| ())?;
    let representation = parsed
        .object()
        .get(Tag(0x0028, 0x0103))
        .ok_or(())?
        .to_int::<u16>()
        .map_err(|_| ())?;
    let element = parsed.object().get(Tag(0x7fe0, 0x0010)).ok_or(())?;
    let value = element.value();
    let offsets = value.offset_table().ok_or(())?;
    let fragments = value.fragments().ok_or(())?;
    let count = usize::try_from(case["fragments"].as_u64().ok_or(())?).map_err(|_| ())?;
    if !offsets.is_empty()
        || fragments.len() != count
        || fragments
            .iter()
            .any(|fragment| fragment.is_empty() || fragment.len() % 2 != 0)
    {
        return Err(());
    }
    let prepared = prepare_parsed_video_instance(&parsed).map_err(|_| ())?;
    if Some(prepared.transfer_syntax_uid()) != case["syntax"].as_str() {
        return Err(());
    }
    let codec = codec_for_transfer_syntax(prepared.transfer_syntax_uid()).ok_or(())?;
    let table = demux(prepared.stream().as_bytes(), codec).map_err(|_| ())?;
    let config = table.codec_config();
    let declarations = prepared.declarations();
    // PS3.5 8.2.5 colour wrappers declare three samples per pixel with
    // Planar Configuration 0. A MONOCHROME2 wrapper, allowed only under an
    // MPEG-2 video transfer syntax (PS3.5 8.2.5), declares one sample per
    // pixel and no Planar Configuration, per PS3.3 C.7.6.3.1.3. Refuse any
    // other declaration shape by name.
    let declarations_ok = match (
        codec,
        declarations.samples_per_pixel,
        declarations.planar_configuration,
    ) {
        (VideoCodec::Mpeg2, 1, None) => true,
        (_, 3, Some(0)) => true,
        (_, _, _) => false,
    };
    let depth = u16::try_from(case["depth"].as_u64().ok_or(())?).map_err(|_| ())?;
    if prepared.bits_stored() != depth
        || high_bit != depth.checked_sub(1).ok_or(())?
        || representation != 0
        || declarations.bits_allocated != if depth == 10 { 16 } else { 8 }
        || !declarations_ok
    {
        return Err(());
    }
    let facts = json!({ "schemaVersion": 1, "case": case_name,
        "validationScope": case["validationScope"], "gaps": case["gaps"],
        "sopClass": case["sopClass"], "modality": case["modality"],
        "highBit": high_bit, "pixelRepresentation": representation,
        "inputSha256": format!("{:x}", Sha256::digest(&bytes)),
        "streamSha256": format!("{:x}", Sha256::digest(prepared.stream().as_bytes())),
        "syntax": prepared.transfer_syntax_uid(), "bitsStored": prepared.bits_stored(),
        "codec": format!("{codec:?}"), "container": format!("{:?}", table.container()),
        "codecString": config.codec_string, "samples": table.samples().len(),
        "codedSize": { "width": config.coded_size.width, "height": config.coded_size.height },
        "visibleSize": { "width": config.visible_size.width, "height": config.visible_size.height },
        "timescale": table.timescale().map(std::num::NonZeroU32::get),
        "pts": table.samples().iter().map(|sample| sample.pts.to_string()).collect::<Vec<_>>(),
        "randomAccess": table.samples().iter().enumerate().filter_map(|(n,sample)| sample.starts_decode.then_some(n)).collect::<Vec<_>>(),
        "declarations": { "rows": declarations.rows, "columns": declarations.columns,
            "frames": declarations.number_of_frames, "bitsAllocated": declarations.bits_allocated,
            "samplesPerPixel": declarations.samples_per_pixel, "planarConfiguration": declarations.planar_configuration },
        "fragments": count, "offsetTableEntries": offsets.len() });
    fs::write(stream_out, prepared.stream().as_bytes()).map_err(|_| ())?;
    fs::write(
        facts_out,
        serde_json::to_vec_pretty(&facts).map_err(|_| ())?,
    )
    .map_err(|_| ())?;
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let result = match args.as_slice() {
        [_, name, root, stream, facts] => name
            .to_str()
            .ok_or(())
            .and_then(|name| extract(name, Path::new(root), Path::new(stream), Path::new(facts))),
        _ => Err(()),
    };
    if result.is_err() {
        eprintln!("synthetic video corpus extraction refused");
        std::process::exit(1);
    }
}
