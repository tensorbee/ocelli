//! A descriptive comparison of two completed SwiftShader reference runs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ocelli_oracle::frame::{ChannelSet, Frame, Rect, difference};
use ocelli_oracle::render_hash::render_hash;
use ocelli_oracle::sidecar::Run;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const INPUT_KEYS: [&str; 5] = [
    "manifestSha256",
    "renderParamsSha256",
    "unsupportedSha256",
    "volumeParamsSha256",
    "volumeTruthSha256",
];

pub(super) fn measure(left: &Path, right: &Path) -> Result<Value, String> {
    let left = Run::load(left).map_err(|_| "a reference bundle failed structural validation")?;
    let right = Run::load(right).map_err(|_| "a reference bundle failed structural validation")?;
    let packages = pins(&left.json)?;
    if packages != pins(&right.json)? {
        return Err("reference package pins disagree".to_owned());
    }
    let a = Capture::read(&left, &packages)?;
    let b = Capture::read(&right, &packages)?;
    if a.host
        .trim_end_matches('.')
        .eq_ignore_ascii_case(b.host.trim_end_matches('.'))
    {
        return Err("both runs identify the same recorded host".to_owned());
    }
    if a.browser == b.browser {
        return Err("both runs report the same Chromium build".to_owned());
    }
    if a.inputs != b.inputs || a.inventory != b.inventory {
        return Err("reference input digests or declarations disagree".to_owned());
    }
    if !left
        .views
        .iter()
        .map(|(id, view)| (id, view.kind, &view.path, &view.subject))
        .eq(right
            .views
            .iter()
            .map(|(id, view)| (id, view.kind, &view.path, &view.subject)))
    {
        return Err("reference view sets disagree".to_owned());
    }

    let mut exact = 0;
    let mut channels = [Channel::default(); 4];
    for (id, view) in &left.views {
        let first = a.read_frame(&left, id)?;
        let second = b.read_frame(&right, id)?;
        if (first.width(), first.height()) != (second.width(), second.height()) {
            return Err("reference frame layouts disagree".to_owned());
        }
        if render_hash(view.kind, id, &first) == render_hash(view.kind, id, &second) {
            exact += 1;
        } else {
            accumulate(&first, &second, &mut channels)?;
        }
    }
    let mut environments = [a.fingerprint, b.fingerprint];
    environments.sort();
    Ok(json!({
        "schemaVersion": 1, "scope": "reference-render-byte-observation",
        "environmentFingerprints": environments, "inputDigests": a.inputs,
        "views": left.views.len(), "byteIdenticalViews": exact,
        "differingViews": left.views.len() - exact,
        "rgbaChannels": channels,
    }))
}

#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    changed_samples: u64,
    max_absolute_code_difference: u8,
}

impl Channel {
    fn record(&mut self, count: u64, max: u8) {
        self.changed_samples += count;
        self.max_absolute_code_difference = self.max_absolute_code_difference.max(max);
    }
}

fn accumulate(first: &Frame, second: &Frame, channels: &mut [Channel; 4]) -> Result<(), String> {
    let diff = difference(
        first,
        second,
        Rect::full(first.width(), first.height()),
        ChannelSet::Rgb,
    )
    .map_err(|_| "reference RGBA statistics failed")?;
    let [red, green, blue, alpha] = channels;
    for (total, stats) in [red, green, blue].into_iter().zip(diff.full.channels()) {
        total.record(stats.count_over(0), stats.max_abs_diff());
    }
    for (a, b) in first
        .bytes()
        .iter()
        .skip(3)
        .step_by(4)
        .zip(second.bytes().iter().skip(3).step_by(4))
    {
        let difference = a.abs_diff(*b);
        alpha.record(u64::from(difference > 0), difference);
    }
    Ok(())
}

struct Capture<'a> {
    host: &'a str,
    browser: &'a str,
    fingerprint: String,
    inputs: BTreeMap<String, String>,
    inventory: Inventory<'a>,
    frame_digests: BTreeMap<&'a str, &'a str>,
}

impl<'a> Capture<'a> {
    fn read(run: &'a Run, packages: &BTreeMap<&str, &str>) -> Result<Self, String> {
        let record = &run.json;
        let passes = record
            .pointer("/determinism/passes")
            .and_then(Value::as_u64);
        if record.get("partial") != Some(&Value::Bool(false))
            || record.get("inject") != Some(&Value::Null)
            || record.get("ocelliCandidateExecution").is_some()
            || record
                .pointer("/referenceCapture/version")
                .and_then(Value::as_u64)
                != Some(1)
            || record.pointer("/checks/volumePass") != Some(&Value::Bool(true))
            || record.pointer("/determinism/measured") != Some(&Value::Bool(true))
            || record.pointer("/determinism/matched") != Some(&Value::Bool(true))
            || record
                .pointer("/determinism/mismatches")
                .and_then(Value::as_array)
                .is_none_or(|v| !v.is_empty())
            || passes.is_none_or(|count| count < 2)
            || passes
                != record
                    .pointer("/checks/determinismPasses")
                    .and_then(Value::as_u64)
            || run.views.is_empty()
        {
            return Err(
                "requires complete reference renders with two matching local passes".to_owned(),
            );
        }

        let fields = record.as_object().ok_or("invalid reference run record")?;
        let mut inputs = run.digests();
        let assets = text(record, "/referenceCapture/pageAssetsSha256")?;
        if !valid_digest(assets) {
            return Err("invalid reference page asset digest".to_owned());
        }
        if INPUT_KEYS.iter().any(|key| !inputs.contains_key(*key))
            || fields.iter().any(|(key, value)| {
                key.ends_with("Sha256") && value.as_str().is_none_or(|value| !valid_digest(value))
            })
        {
            return Err("reference input digests are missing or malformed".to_owned());
        }

        inputs.insert("pageAssetsSha256".to_owned(), assets.to_owned());

        let stack = record.get("page").ok_or("missing stack environment")?;
        let volume = record
            .get("volumePage")
            .ok_or("missing volume environment")?;
        let (browser, stack_fields) = page(stack)?;
        let (volume_browser, volume_fields) = page(volume)?;
        for environment in [stack, volume] {
            if Some(text(environment, "/versions/cornerstoneCore")?)
                != packages.get("@cornerstonejs/core").copied()
            {
                return Err("page Cornerstone version disagrees with package pins".to_owned());
            }
        }
        if browser != volume_browser {
            return Err("stack and volume used different Chromium builds".to_owned());
        }

        let host = text(record, "/host/hostname")?.trim();
        if host.trim_end_matches('.').is_empty() {
            return Err("missing recorded hostname".to_owned());
        }
        let fingerprint_data = (
            "ocelli-reference-environment-v1",
            text(record, "/host/platform")?,
            text(record, "/host/release")?,
            text(record, "/host/arch")?,
            text(record, "/host/node")?,
            packages,
            browser,
            stack_fields,
            volume_fields,
        );
        let bytes =
            serde_json::to_vec(&fingerprint_data).map_err(|_| "environment encoding failed")?;
        let (inventory, frame_digests) = declarations(record)?;
        if !frame_digests
            .keys()
            .copied()
            .eq(run.views.keys().map(String::as_str))
        {
            return Err(
                "declared reference frame hashes do not cover the view inventory".to_owned(),
            );
        }
        Ok(Self {
            host,
            browser,
            fingerprint: format!("{:x}", Sha256::digest(bytes)),
            inputs,
            inventory,
            frame_digests,
        })
    }

    fn read_frame(&self, run: &Run, id: &str) -> Result<Frame, String> {
        let frame = run
            .read_frame(id)
            .map_err(|_| "a reference frame failed byte validation")?;
        let sidecar_digest = run
            .sidecars
            .get(id)
            .and_then(|sidecar| sidecar.json.pointer("/frame/sha256"))
            .and_then(Value::as_str);
        if self.frame_digests.get(id).copied() != sidecar_digest {
            return Err("declared reference frame hash disagrees with its sidecar".to_owned());
        }
        Ok(frame)
    }
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn text<'a>(value: &'a Value, field: &str) -> Result<&'a str, String> {
    value
        .pointer(field)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("missing or empty reference field {field}"))
}

fn pins(record: &Value) -> Result<BTreeMap<&str, &str>, String> {
    let versions = record
        .get("packages")
        .and_then(Value::as_object)
        .ok_or("missing reference package pins")?;
    let manifest: Value = serde_json::from_str(include_str!("../../../package.json"))
        .map_err(|_| "invalid oracle package manifest")?;
    for group in ["dependencies", "devDependencies"] {
        let required = manifest
            .get(group)
            .and_then(Value::as_object)
            .ok_or("missing oracle dependency list")?;
        if required.keys().any(|name| !versions.contains_key(name)) {
            return Err("missing required reference package pin".to_owned());
        }
    }
    versions
        .iter()
        .map(|(name, value)| {
            value
                .as_str()
                .filter(|v| !v.trim().is_empty())
                .map(|v| (name.as_str(), v))
                .ok_or_else(|| "invalid reference package pin".to_owned())
        })
        .collect()
}

type PageFields<'a> = BTreeMap<&'static str, &'a Value>;

fn page(value: &Value) -> Result<(&str, PageFields<'_>), String> {
    let browser = text(value, "/browserVersion")?;
    if browser.split('.').count() != 4
        || !browser.split('.').all(|part| {
            part.parse::<u32>()
                .is_ok_and(|number| number.to_string() == part)
        })
    {
        return Err("invalid observed Chromium build".to_owned());
    }
    if !text(value, "/rendering/renderer")?.contains("SwiftShader")
        || text(value, "/rendering/effectiveRenderBackend")? != "gpu"
        || value
            .pointer("/rendering/softwareRasterizer")
            .and_then(Value::as_bool)
            != Some(true)
        || value.pointer("/rendering/webgl").and_then(Value::as_bool) != Some(true)
        || value.pointer("/rendering/webgl2").and_then(Value::as_bool) != Some(true)
        || value
            .pointer("/rendering/useCPURendering")
            .and_then(Value::as_bool)
            != Some(false)
        || value
            .pointer("/rendering/devicePixelRatio")
            .and_then(Value::as_u64)
            != Some(1)
        || value
            .pointer("/rendering/maxTextureSize")
            .and_then(Value::as_u64)
            .is_none_or(|size| size == 0)
    {
        return Err("requires observed SwiftShader WebGL2 at device pixel ratio 1".to_owned());
    }
    text(value, "/versions/userAgent")?;
    text(value, "/versions/cornerstoneCore")?;
    let strings_and_numbers = [
        "/versions/userAgent",
        "/versions/cornerstoneCore",
        "/rendering/renderer",
        "/rendering/effectiveRenderBackend",
        "/rendering/devicePixelRatio",
        "/rendering/maxTextureSize",
    ];
    let flags = [
        "/rendering/softwareRasterizer",
        "/rendering/webgl",
        "/rendering/webgl2",
        "/rendering/useCPURendering",
        "/rendering/norm16",
        "/rendering/norm16Linear",
        "/rendering/float",
        "/rendering/floatLinear",
        "/rendering/halfFloat",
    ];
    let mut fields: BTreeMap<_, _> = strings_and_numbers
        .into_iter()
        .filter_map(|key| value.pointer(key).map(|field| (key, field)))
        .collect();
    for key in flags {
        let flag = value
            .pointer(key)
            .filter(|flag| flag.is_boolean())
            .ok_or("missing WebGL capability flag")?;
        fields.insert(key, flag);
    }
    Ok((browser, fields))
}

type Inventory<'a> = BTreeMap<(&'static str, &'a str), Vec<&'a Value>>;

type FrameDigests<'a> = BTreeMap<&'a str, &'a str>;

fn declarations(record: &Value) -> Result<(Inventory<'_>, FrameDigests<'_>), String> {
    let mut inventory = BTreeMap::new();
    let mut digests = BTreeMap::new();
    let mut rendered = 0;
    let mut built = 0;
    let mut reformats = 0;

    let rows = nonempty_array(record, "/rows")?;
    for row in rows {
        let id = text(row, "/id")?;
        let path = row
            .get("path")
            .filter(|path| path.is_string())
            .ok_or("missing reference stack path")?;
        let ok = row
            .get("ok")
            .filter(|value| value.is_boolean())
            .ok_or("missing reference row render disposition")?;
        let boundary = row
            .get("boundary")
            .ok_or("missing reference stack boundary")?;
        match (ok.as_bool(), boundary.is_null(), boundary.is_string()) {
            (Some(true), true, false) => {
                register_frame(row, id, &mut digests)?;
                rendered += 1;
            }
            (Some(false), false, true) if row.get("sha256").is_some_and(Value::is_null) => {}
            _ => return Err("inconsistent reference row render disposition".to_owned()),
        }
        if text(row, "/kind")? != "stack"
            || inventory
                .insert(("stack", id), vec![path, ok, boundary])
                .is_some()
        {
            return Err("duplicate or invalid reference stack declaration".to_owned());
        }
    }

    let orientations = nonempty_array(record, "/referenceCapture/volumeOrientations")?;
    let expected: BTreeSet<_> = orientations.iter().filter_map(Value::as_str).collect();
    if expected.len() != orientations.len() || expected.contains("") {
        return Err("invalid reference reformat orientation inventory".to_owned());
    }
    let volumes = nonempty_array(record, "/volumes")?;
    for volume in volumes {
        let id = text(volume, "/id")?;
        let series = volume
            .get("seriesDirectory")
            .filter(|path| path.is_string())
            .ok_or("missing reference series path")?;
        let members = volume
            .get("memberCount")
            .filter(|value| value.as_u64().is_some_and(|n| n > 0))
            .ok_or("missing reference volume member count")?;
        let outcome = volume
            .get("outcome")
            .ok_or("missing reference volume outcome")?;
        let boundary = volume
            .get("boundary")
            .ok_or("missing reference volume boundary")?;
        let frames = volume
            .get("frames")
            .and_then(Value::as_array)
            .ok_or("missing reference reformat declarations")?;
        match (outcome.as_str(), boundary.is_null(), frames.is_empty()) {
            (Some("built"), true, false) => {
                built += 1;
                let mut observed = BTreeSet::new();
                for frame in frames {
                    let frame_id = text(frame, "/id")?;
                    let orientation = text(frame, "/orientation")?;
                    if frame_id != format!("{id}__{orientation}") || !observed.insert(orientation) {
                        return Err("invalid reference reformat orientation declaration".to_owned());
                    }
                    register_frame(frame, frame_id, &mut digests)?;
                }
                if observed != expected {
                    return Err("incomplete reference reformat orientation inventory".to_owned());
                }
                reformats += frames.len();
            }
            (Some("refused-as-declared"), false, true) if boundary.is_string() => {}
            _ => return Err("incomplete reference volume declaration".to_owned()),
        }
        if inventory
            .insert(("volume", id), vec![series, members, outcome, boundary])
            .is_some()
        {
            return Err("duplicate reference volume declaration".to_owned());
        }
    }

    let refused = volumes.len() - built;
    for (pointer, observed) in [
        ("/boundaries/applicable", rows.len()),
        ("/boundaries/reached", rows.len()),
        ("/boundaries/readBack", rendered),
        ("/boundaries/unsupported", rows.len() - rendered),
        ("/boundaries/volumesApplicable", volumes.len()),
        ("/boundaries/volumesBuilt", built),
        ("/boundaries/volumesRefused", refused),
        ("/boundaries/volumesRefusedAsDeclared", refused),
        (
            "/boundaries/reformatsDeclared",
            volumes.len().saturating_mul(expected.len()),
        ),
        ("/boundaries/reformatsPresented", reformats),
        ("/boundaries/reformatsReadBack", reformats),
        ("/boundaries/reformatsWritten", reformats),
    ] {
        if u64::try_from(observed).ok() != record.pointer(pointer).and_then(Value::as_u64) {
            return Err("incomplete reference declaration inventory".to_owned());
        }
    }
    Ok((inventory, digests))
}

fn nonempty_array<'a>(record: &'a Value, field: &str) -> Result<&'a [Value], String> {
    record
        .pointer(field)
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .map(Vec::as_slice)
        .ok_or_else(|| format!("missing reference inventory {field}"))
}

fn register_frame<'a>(
    record: &'a Value,
    id: &'a str,
    digests: &mut FrameDigests<'a>,
) -> Result<(), String> {
    let digest = text(record, "/sha256")?;
    if !valid_digest(digest) || digests.insert(id, digest).is_some() {
        return Err("invalid or duplicate reference frame hash declaration".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn record(host: &str, browser: &str) -> Value {
        let page = json!({
            "browserVersion": browser,
            "versions": {"cornerstoneCore": "1", "userAgent": "synthetic UA"},
            "rendering": {
                "renderer": "SwiftShader", "effectiveRenderBackend": "gpu",
                "maxTextureSize": 2048, "devicePixelRatio": 1, "softwareRasterizer": true,
                "webgl": true, "webgl2": true, "useCPURendering": false, "norm16": false,
                "norm16Linear": false, "float": true, "floatLinear": true, "halfFloat": true
            }
        });
        let manifest: Value =
            serde_json::from_str(include_str!("../../../package.json")).unwrap_or(Value::Null);
        let versions: BTreeMap<_, _> = ["dependencies", "devDependencies"]
            .into_iter()
            .filter_map(|group| manifest.get(group).and_then(Value::as_object))
            .flat_map(|values| values.keys().map(|name| (name, "1")))
            .collect();
        json!({
            "referenceCapture": {"version":1,"browserMode":"playwright-managed","volumeOrientations":["AXIAL"],"pageAssetsSha256":"6".repeat(64)},
            "host": {
                "hostname": host, "platform": "test", "release": "1", "arch": "arm64", "node": "v1"
            },
            "packages": versions,
            "page": page, "volumePage": page,
            "manifestSha256": "a".repeat(64), "renderParamsSha256": "b".repeat(64),
            "unsupportedSha256": "c".repeat(64), "volumeParamsSha256": "d".repeat(64),
            "volumeTruthSha256": "e".repeat(64), "partial": false, "inject": null,
            "checks": {"volumePass": true, "determinismPasses": 2},
            "determinism": {"passes": 2, "matched": true, "measured": true, "mismatches":[]},
            "boundaries": {
                "applicable":2,"reached":2,"readBack":2,"unsupported":0,"volumesApplicable":1,
                "volumesBuilt":1,"volumesRefused":0,"volumesRefusedAsDeclared":0,
                "reformatsDeclared":1,"reformatsPresented":1,"reformatsReadBack":1,"reformatsWritten":1
            },
            "rows": [
                {"kind":"stack", "id":"a", "path":"synthetic/a", "ok":true, "boundary":null},
                {"kind":"stack", "id":"b", "path":"synthetic/b", "ok":true, "boundary":null}
            ],
            "volumes": [{
                "id":"volume", "seriesDirectory":"synthetic", "memberCount":2,
                "outcome":"built", "boundary":null,
                "frames":[{"id":"volume__AXIAL","orientation":"AXIAL"}]
            }],
        })
    }

    fn write_record(path: &Path, record: &Value) -> std::io::Result<()> {
        fs::write(path.join("run.json"), record.to_string())
    }

    fn write_bundle(
        path: &Path,
        record: &mut Value,
        b: [u8; 4],
    ) -> Result<(), Box<dyn std::error::Error>> {
        fs::create_dir_all(path)?;
        for (index, (id, rgba)) in [("a", [50, 60, 70, 255]), ("b", b)].into_iter().enumerate() {
            let frame = Frame::new(1, 1, rgba.to_vec())?;
            let sidecar = json!({
                "kind":"stack", "frame":{"width":1,"height":1,"sha256":frame.sha256_hex()},
                "row":{"categories":["mono16"]},
            });
            fs::write(path.join(format!("{id}.raw")), frame.bytes())?;
            fs::write(path.join(format!("{id}.json")), sidecar.to_string())?;
            let row = record
                .pointer_mut(&format!("/rows/{index}"))
                .and_then(Value::as_object_mut)
                .ok_or("missing fixture row")?;
            row.insert("sha256".to_owned(), json!(frame.sha256_hex()));
        }
        let reformat = Frame::black(1, 1);
        let digest = reformat.sha256_hex();
        fs::write(path.join("volume__AXIAL.raw"), reformat.bytes())?;
        let sidecar = json!({
            "kind":"volume-reformat", "frame":{"width":1,"height":1,"sha256":digest},
            "volume":{"members":[]}
        });
        fs::write(path.join("volume__AXIAL.json"), sidecar.to_string())?;
        let declared = record
            .pointer_mut("/volumes/0/frames/0")
            .and_then(Value::as_object_mut)
            .ok_or("missing fixture volume frame")?;
        declared.insert("sha256".to_owned(), json!(digest));
        write_record(path, record)?;
        Ok(())
    }

    #[test]
    fn complete_bundles_measure_symmetrically_and_refuse_false_evidence()
    -> Result<(), Box<dyn std::error::Error>> {
        struct RemoveFixture(std::path::PathBuf);
        impl Drop for RemoveFixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let dir = std::env::temp_dir().join(format!("ocelli-f335-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let _cleanup = RemoveFixture(dir.clone());
        let left = dir.join("left");
        let right = dir.join("right");
        let mut left_record = record("machine-one", "151.0.1.2");
        let mut right_record = record("machine-two", "152.0.1.2");
        write_bundle(&left, &mut left_record, [50, 60, 70, 255])?;
        write_bundle(&right, &mut right_record, [50, 58, 70, 252])?;

        let measured = measure(&left, &right)?;
        assert_eq!(measured, measure(&right, &left)?);
        assert_eq!(measured.get("byteIdenticalViews"), Some(&json!(2)));
        assert_eq!(measured.get("differingViews"), Some(&json!(1)));
        assert_eq!(
            measured.pointer("/rgbaChannels/1/changedSamples"),
            Some(&json!(1))
        );
        assert_eq!(
            measured.pointer("/rgbaChannels/1/maxAbsoluteCodeDifference"),
            Some(&json!(2))
        );
        assert_eq!(
            measured.pointer("/rgbaChannels/3/maxAbsoluteCodeDifference"),
            Some(&json!(3))
        );
        assert!(!measured.to_string().contains("machine-"));
        assert!(!measured.to_string().contains("synthetic/"));

        let loaded = Run::load(&right)?;
        let fingerprint = |run: &Run| -> Result<String, String> {
            Ok(Capture::read(run, &pins(&run.json)?)?.fingerprint)
        };
        let mut renamed = loaded.clone();
        *renamed
            .json
            .pointer_mut("/host/hostname")
            .ok_or("missing fixture hostname")? = json!("another-machine");
        assert_eq!(fingerprint(&loaded)?, fingerprint(&renamed)?);
        *renamed
            .json
            .pointer_mut("/page/rendering/maxTextureSize")
            .ok_or("missing fixture texture size")? = json!(4096);
        assert_ne!(fingerprint(&loaded)?, fingerprint(&renamed)?);

        let pin_cases = [
            (
                "/host/hostname",
                json!("MACHINE-ONE."),
                "same recorded host",
            ),
            ("/partial", json!(true), "two matching local passes"),
            (
                "/referenceCapture/pageAssetsSha256",
                json!("5".repeat(64)),
                "digests or declarations disagree",
            ),
            ("/inject", json!("fixture"), "two matching local passes"),
            (
                "/determinism/matched",
                json!(false),
                "two matching local passes",
            ),
            ("/determinism/passes", json!(1), "two matching local passes"),
            (
                "/referenceCapture/version",
                Value::Null,
                "two matching local passes",
            ),
            (
                "/manifestSha256",
                json!("f".repeat(64)),
                "digests or declarations disagree",
            ),
            (
                "/manifestSha256",
                json!(false),
                "digests are missing or malformed",
            ),
            (
                "/boundaries/applicable",
                json!(3),
                "incomplete reference declaration",
            ),
            (
                "/rows/0/path",
                json!("synthetic/different"),
                "digests or declarations disagree",
            ),
            (
                "/volumePage/rendering/softwareRasterizer",
                json!(false),
                "SwiftShader WebGL2",
            ),
            (
                "/volumePage/versions/cornerstoneCore",
                json!("2"),
                "disagrees with package pins",
            ),
            (
                "/volumes/0/frames/0/orientation",
                json!("SAGITTAL"),
                "invalid reference reformat orientation",
            ),
            (
                "/rows/0/sha256",
                json!("f".repeat(64)),
                "hash disagrees with its sidecar",
            ),
        ];
        for (field, value, expected) in pin_cases {
            let mut changed = right_record.clone();
            *changed
                .pointer_mut(field)
                .ok_or("missing fixture control field")? = value;
            write_record(&right, &changed)?;
            assert!(
                measure(&left, &right)
                    .err()
                    .is_some_and(|message| message.contains(expected)),
                "unexpected outcome for fixture control {field}"
            );
        }

        let mut same_chromium = right_record.clone();
        for page in ["/page/browserVersion", "/volumePage/browserVersion"] {
            *same_chromium
                .pointer_mut(page)
                .ok_or("missing fixture browser build")? = json!("151.0.1.2");
        }
        write_record(&right, &same_chromium)?;
        assert!(
            measure(&left, &right)
                .err()
                .is_some_and(|message| message.contains("same Chromium build"))
        );
        write_record(&right, &right_record)?;
        let mut incomplete = right_record.clone();
        *incomplete
            .pointer_mut("/volumes/0/frames")
            .ok_or("missing fixture declaration")? = json!([]);
        for (path, mut record) in [(&left, left_record), (&right, incomplete)] {
            fs::remove_file(path.join("volume__AXIAL.raw"))?;
            fs::remove_file(path.join("volume__AXIAL.json"))?;
            *record
                .pointer_mut("/volumes/0/frames")
                .ok_or("missing fixture frames")? = json!([]);
            write_record(path, &record)?;
        }
        assert!(
            measure(&left, &right)
                .err()
                .is_some_and(|message| message.contains("incomplete reference volume"))
        );
        write_bundle(
            &left,
            &mut record("machine-one", "151.0.1.2"),
            [50, 60, 70, 255],
        )?;
        write_bundle(
            &right,
            &mut record("machine-two", "152.0.1.2"),
            [50, 58, 70, 252],
        )?;
        fs::write(right.join("a.raw"), [49, 60, 70, 255])?;
        assert!(
            measure(&left, &right)
                .err()
                .is_some_and(|message| message.contains("byte validation"))
        );
        fs::remove_file(right.join("a.raw"))?;
        assert!(
            measure(&left, &right)
                .err()
                .is_some_and(|message| message.contains("structural validation"))
        );
        Ok(())
    }
}
