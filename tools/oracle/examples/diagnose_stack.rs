//! Account for bounded stack outputs and localise differences in verified RGBA.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ocelli_oracle::attribution::image_rect_for;
use ocelli_oracle::frame::{Frame, Rect};
use ocelli_oracle::produce::stack_selection_reason;
use ocelli_oracle::sidecar::{Run, ViewKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [reference, cpu, gpu] = arguments.as_slice() else {
        eprintln!("usage: diagnose_stack REFERENCE CPU_OUTPUT GPU_OUTPUT");
        return ExitCode::FAILURE;
    };
    match diagnose(reference, cpu, gpu) {
        Ok(report) => {
            println!("{report:#}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("diagnose_stack: {problem}");
            ExitCode::FAILURE
        }
    }
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    pixels: u64,
    changed_pixels: u64,
    max_absolute_code_difference: u8,
}

fn frame_regions(left: &Frame, right: &Frame, image: Rect) -> Result<[Region; 3], String> {
    if left.width() != right.width() || left.height() != right.height() {
        return Err("paired stack canvas sizes disagree".to_owned());
    }
    if image.x0 + image.width > left.width() || image.y0 + image.height > left.height() {
        return Err("stack rectangle exceeds the canvas".to_owned());
    }

    let interior = Rect::new(
        image.x0.saturating_add(1),
        image.y0.saturating_add(1),
        image.width.saturating_sub(2),
        image.height.saturating_sub(2),
    )
    .map_err(|_| "invalid stack interior".to_owned())?;
    let mut regions: [Region; 3] = std::array::from_fn(|_| Region::default());
    let [inside, rim, letterbox] = &mut regions;
    for y in 0..left.height() {
        for x in 0..left.width() {
            let region = if interior.contains(x, y) {
                &mut *inside
            } else if image.contains(x, y) {
                &mut *rim
            } else {
                &mut *letterbox
            };
            let a = left.pixel(x, y).map_err(|_| "invalid CPU canvas")?;
            let b = right.pixel(x, y).map_err(|_| "invalid GPU canvas")?;
            let difference = a
                .into_iter()
                .zip(b)
                .map(|(a, b)| a.abs_diff(b))
                .max()
                .unwrap_or(0);
            region.pixels += 1;
            region.changed_pixels += u64::from(difference > 0);
            region.max_absolute_code_difference =
                region.max_absolute_code_difference.max(difference);
        }
    }
    Ok(regions)
}

#[derive(Deserialize)]
struct Dispositions {
    resources: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    disposition: String,
    reason: String,
}

impl Case {
    fn produced(&self) -> bool {
        self.disposition == "compared"
            || (self.disposition == "failed" && self.reason == "comparator-refused")
    }

    fn category(&self) -> Option<&'static str> {
        match (self.disposition.as_str(), self.reason.as_str()) {
            ("compared", "pass") => Some("comparedPass"),
            ("compared", "unmeasured") => Some("comparedUnmeasured"),
            ("compared", "pixel-fail") => Some("comparedFail"),
            ("unsupported", _) => Some("excluded"),
            ("unrun", _) => Some("unrun"),
            ("failed", "comparator-refused") => Some("comparatorRefused"),
            ("failed", "gpu-upload-refused") => Some("gpuUploadRefused"),
            ("failed", _) => Some("otherProductionFailure"),
            _ => None,
        }
    }
}

fn inventory(
    source_ids: &BTreeMap<&str, Option<&str>>,
    cases: Vec<Case>,
    candidate_ids: &BTreeSet<&str>,
) -> Result<BTreeMap<String, Case>, String> {
    let mut inventory = BTreeMap::new();
    for case in cases {
        if case.category().is_none() {
            return Err("unknown stack disposition".to_owned());
        }
        let exclusion = source_ids
            .get(case.id.as_str())
            .ok_or("unexpected stack disposition")?;
        let recorded = (case.disposition == "unsupported").then_some(case.reason.as_str());
        if recorded != *exclusion {
            return Err("stack dispositions disagree with reference selection".to_owned());
        }
        if inventory.insert(case.id.clone(), case).is_some() {
            return Err("duplicate stack disposition".to_owned());
        }
    }
    if inventory.len() != source_ids.len() {
        return Err("stack dispositions do not account for the reference inventory".to_owned());
    }
    let produced = inventory
        .values()
        .filter(|case| case.produced())
        .map(|case| case.id.as_str());
    if !produced.eq(candidate_ids.iter().copied()) {
        return Err("produced stack dispositions do not match the candidate frames".to_owned());
    }
    Ok(inventory)
}

fn diagnose(reference: &Path, cpu: &Path, gpu: &Path) -> Result<Value, String> {
    let reference = Run::load(reference).map_err(|_| "cannot load reference run")?;
    if reference.json.get("partial").and_then(Value::as_bool) != Some(false) {
        return Err("stack diagnostics require the full reference".to_owned());
    }
    let mut source_ids = BTreeMap::new();
    for (id, view) in &reference.views {
        reference
            .read_frame(id)
            .map_err(|_| "reference frame failed validation")?;
        let sidecar = reference
            .sidecars
            .get(id)
            .ok_or("missing reference sidecar")?;
        let exclusion = match view.kind {
            ViewKind::Stack => stack_selection_reason(&sidecar.json),
            ViewKind::VolumeReformat => Some("volume-reformat"),
        };
        source_ids.insert(id.as_str(), exclusion);
    }
    let rows = reference
        .json
        .get("rows")
        .and_then(Value::as_array)
        .ok_or("missing reference rows")?;
    for row in rows {
        let rendered = row
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or("reference stack row lacks a boolean render disposition")?;
        if !rendered {
            let id = row
                .get("id")
                .and_then(Value::as_str)
                .ok_or("missing refused row ID")?;
            if source_ids
                .insert(id, Some("reference-row-not-rendered"))
                .is_some()
            {
                return Err("duplicate refused stack row".to_owned());
            }
        }
    }

    let (cpu, cpu_cases) = load_output(&reference, &source_ids, cpu, "C")?;
    let (gpu, gpu_cases) = load_output(&reference, &source_ids, gpu, "A")?;
    let mut cpu_outcomes = BTreeMap::new();
    let mut gpu_outcomes = BTreeMap::new();
    let mut pair_states = BTreeMap::new();
    let mut patterns = BTreeMap::new();
    let names = ["interior", "insideRim", "letterbox"];
    let mut totals: [Region; 3] = std::array::from_fn(|_| Region::default());

    for (id, cpu_case) in &cpu_cases {
        let gpu_case = gpu_cases.get(id).ok_or("missing GPU stack disposition")?;
        let cpu_outcome = cpu_case.category().ok_or("unknown CPU disposition")?;
        let gpu_outcome = gpu_case.category().ok_or("unknown GPU disposition")?;
        *cpu_outcomes.entry(cpu_outcome).or_insert(0_u64) += 1;
        *gpu_outcomes.entry(gpu_outcome).or_insert(0_u64) += 1;

        let pair_state = match (cpu_case.produced(), gpu_case.produced()) {
            (true, true) => "bothProduced",
            (true, false) => "cpuOnly",
            (false, true) => "gpuOnly",
            (false, false) if cpu_outcome == "excluded" => "excluded",
            (false, false) => "neitherProduced",
        };
        *pair_states.entry(pair_state).or_insert(0_u64) += 1;
        let left = read_produced_frame(&cpu, &reference, id, cpu_case)?;
        let right = read_produced_frame(&gpu, &reference, id, gpu_case)?;
        let (Some(left), Some(right)) = (left, right) else {
            continue;
        };
        let reference_sidecar = reference.sidecars.get(id).ok_or("missing stack sidecar")?;
        let image = image_rect_for(
            ViewKind::Stack,
            reference_sidecar,
            left.width(),
            left.height(),
        )
        .map_err(|_| "invalid reference stack rectangle")?;
        let regions = frame_regions(&left, &right, image)?;
        let different: Vec<_> = names
            .into_iter()
            .zip(&regions)
            .filter_map(|(name, region)| (region.changed_pixels > 0).then_some(name))
            .collect();
        let pattern = if different.is_empty() {
            "exact".to_owned()
        } else {
            different.join("+")
        };
        *patterns.entry(pattern).or_insert(0_u64) += 1;
        for (total, region) in totals.iter_mut().zip(regions) {
            total.pixels += region.pixels;
            total.changed_pixels += region.changed_pixels;
            total.max_absolute_code_difference = total
                .max_absolute_code_difference
                .max(region.max_absolute_code_difference);
        }
    }

    Ok(json!({
        "schemaVersion": 1, "scope": "native-stack-diagnostic",
        "views": source_ids.len(), "cpuOutcomes": cpu_outcomes, "gpuOutcomes": gpu_outcomes,
        "pairStates": pair_states, "differencePatterns": patterns,
        "regions": names.into_iter().zip(totals).collect::<BTreeMap<_, _>>(),
    }))
}

fn read_produced_frame(
    candidate: &Run,
    reference: &Run,
    id: &str,
    case: &Case,
) -> Result<Option<Frame>, String> {
    if !case.produced() {
        return Ok(None);
    }
    let sidecar = reference.sidecars.get(id).ok_or("missing stack sidecar")?;
    let frame = candidate
        .read_frame(id)
        .map_err(|_| "candidate stack frame failed validation")?;
    if sidecar.frame_size().ok() != Some((frame.width(), frame.height())) {
        return Err("reference and candidate canvas sizes disagree".to_owned());
    }
    Ok(Some(frame))
}

fn load_output(
    reference: &Run,
    source_ids: &BTreeMap<&str, Option<&str>>,
    path: &Path,
    tier: &str,
) -> Result<(Run, BTreeMap<String, Case>), String> {
    let run = Run::load(&path.join("candidate")).map_err(|_| "cannot load stack candidate run")?;
    if run
        .json
        .pointer("/ocelliCandidateExecution/tier")
        .and_then(Value::as_str)
        != Some(tier)
        || run
            .json
            .pointer("/ocelliCandidateExecution/browser")
            .and_then(Value::as_bool)
            != Some(false)
    {
        return Err(format!("expected a native tier {tier} stack run"));
    }
    let digests = reference.digests();
    if digests.is_empty() || digests != run.digests() {
        return Err("stack input digests disagree".to_owned());
    }
    for (id, view) in &run.views {
        if view.kind != ViewKind::Stack
            || reference
                .views
                .get(id)
                .is_none_or(|source| source.kind != ViewKind::Stack || source.path != view.path)
        {
            return Err("candidate contains a view outside the reference stack".to_owned());
        }
    }
    let bytes = std::fs::read(path.join("dispositions.json"))
        .map_err(|_| "cannot read stack dispositions")?;
    let dispositions: Dispositions =
        serde_json::from_slice(&bytes).map_err(|_| "invalid stack dispositions")?;
    if dispositions.resources != "ran" {
        return Err("stack producer did not run".to_owned());
    }
    let candidate_ids = run.views.keys().map(String::as_str).collect();
    let cases = inventory(source_ids, dispositions.cases, &candidate_ids)?;
    Ok((run, cases))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_partitions_canvas_and_alpha_is_measured() -> Result<(), Box<dyn std::error::Error>>
    {
        // 5×4 canvas: a 3×3 image at (1,0), its only interior pixel at
        // (2,1). One opaque background edit, one rim edit, one alpha edit.
        let left = Frame::black(5, 4);
        let mut right = left.bytes().to_vec();
        for (offset, value) in [(0, 12), (4, 7), ((5 + 2) * 4 + 3, 252)] {
            *right
                .get_mut(offset)
                .ok_or("invalid synthetic RGBA fixture")? = value;
        }
        let right = Frame::new(5, 4, right)?;
        let regions = frame_regions(&left, &right, Rect::new(1, 0, 3, 3)?)?;
        assert_eq!(regions.each_ref().map(|r| r.pixels), [1, 8, 11]);
        assert_eq!(regions.each_ref().map(|r| r.changed_pixels), [1, 1, 1]);
        assert_eq!(
            regions.each_ref().map(|r| r.max_absolute_code_difference),
            [3, 7, 12]
        );
        Ok(())
    }

    #[test]
    fn thin_rectangle_has_no_interior() -> Result<(), String> {
        let frame = Frame::black(2, 3);
        let regions = frame_regions(&frame, &frame, Rect::full(2, 3))?;
        assert_eq!(regions.each_ref().map(|r| r.pixels), [0, 6, 0]);
        assert!(regions.iter().all(|region| region.changed_pixels == 0));
        Ok(())
    }

    #[test]
    fn inventory_rejects_missing_and_duplicate_rows_and_missing_frames() {
        let case = || Case {
            id: "synthetic".to_owned(),
            disposition: "compared".to_owned(),
            reason: "pass".to_owned(),
        };
        let source = BTreeMap::from([("synthetic", None)]);
        let produced = BTreeSet::from(["synthetic"]);
        assert!(inventory(&source, vec![case()], &produced).is_ok());
        assert!(inventory(&source, vec![], &produced).is_err());
        assert!(inventory(&source, vec![case(), case()], &produced).is_err());
        assert!(inventory(&source, vec![case()], &BTreeSet::new()).is_err());
    }
    #[test]
    fn diagnoses_verified_run_bundles_and_refuses_corruption()
    -> Result<(), Box<dyn std::error::Error>> {
        use std::fs;

        struct RemoveFixture(PathBuf);
        impl Drop for RemoveFixture {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        let directory = std::env::temp_dir().join(format!("ocelli-f334-{}", std::process::id()));
        fs::create_dir(&directory)?;
        let _cleanup = RemoveFixture(directory.clone());
        let reference = directory.join("reference");
        let cpu = directory.join("cpu");
        let gpu = directory.join("gpu");
        let frame = Frame::black(2, 2);
        let run = json!({
            "partial": false, "manifestSha256": "a".repeat(64),
            "rows": [{"kind": "stack", "id": "synthetic", "ok": true, "path": "synthetic.dcm"}],
        });
        let sidecar = json!({
            "kind": "stack", "frame": {"width":2, "height":2, "sha256": frame.sha256_hex()},
            "row": {"categories":["mono16"]},
            "image": {"rows":2, "columns":2, "color":false},
            "attributes": {"photometricInterpretation":"MONOCHROME2", "samplesPerPixel":1},
            "canvasPixelsPerSourcePixel": {"vertical": 1.0, "horizontal": 1.0},
        });
        for (dir, tier) in [(&reference, None), (&cpu, Some("C")), (&gpu, Some("A"))] {
            let mut run = run.clone();
            let candidate = if let Some(tier) = tier {
                run.as_object_mut().ok_or("invalid synthetic run")?.insert(
                    "ocelliCandidateExecution".to_owned(),
                    json!({"tier":tier, "browser":false}),
                );
                dir.join("candidate")
            } else {
                dir.clone()
            };
            fs::create_dir_all(&candidate)?;
            fs::write(candidate.join("run.json"), run.to_string())?;
            fs::write(candidate.join("synthetic.json"), sidecar.to_string())?;
            fs::write(candidate.join("synthetic.raw"), frame.bytes())?;
        }

        let case = json!({"id":"synthetic", "disposition":"compared", "reason":"pass"});
        let dispositions = json!({"resources":"ran","cases":[case.clone()]});
        let cpu_dispositions = cpu.join("dispositions.json");
        let gpu_dispositions = gpu.join("dispositions.json");
        fs::write(&cpu_dispositions, dispositions.to_string())?;
        fs::write(&gpu_dispositions, dispositions.to_string())?;
        let report = diagnose(&reference, &cpu, &gpu)?;
        assert_eq!(report.pointer("/differencePatterns/exact"), Some(&json!(1)));
        assert_eq!(
            diagnose(&reference, &gpu, &cpu).err().as_deref(),
            Some("expected a native tier C stack run")
        );

        for (cases, message) in [
            (
                json!([]),
                "stack dispositions do not account for the reference inventory",
            ),
            (json!([case.clone(), case]), "duplicate stack disposition"),
            (
                json!([{"id":"synthetic","disposition":"unsupported","reason":"colour-not-scored"}]),
                "stack dispositions disagree with reference selection",
            ),
        ] {
            fs::write(
                &cpu_dispositions,
                json!({"resources":"ran","cases":cases}).to_string(),
            )?;
            assert_eq!(
                diagnose(&reference, &cpu, &gpu).err().as_deref(),
                Some(message)
            );
        }
        fs::write(cpu_dispositions, dispositions.to_string())?;

        for (raw, message) in [
            (
                gpu.join("candidate/synthetic.raw"),
                "candidate stack frame failed validation",
            ),
            (
                reference.join("synthetic.raw"),
                "reference frame failed validation",
            ),
        ] {
            fs::write(&raw, [0; 16])?;
            assert_eq!(
                diagnose(&reference, &cpu, &gpu).err().as_deref(),
                Some(message)
            );
            fs::write(raw, frame.bytes())?;
        }
        let mut malformed = run.clone();
        malformed
            .get_mut("rows")
            .and_then(Value::as_array_mut)
            .ok_or("missing synthetic rows")?
            .push(json!({"kind":"stack","id":"unexpected","path":"unexpected.dcm"}));
        fs::write(reference.join("run.json"), malformed.to_string())?;
        assert_eq!(
            diagnose(&reference, &cpu, &gpu).err().as_deref(),
            Some("reference stack row lacks a boolean render disposition")
        );
        Ok(())
    }
}
