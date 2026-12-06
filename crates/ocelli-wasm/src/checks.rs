//! Independent, on-demand browser conformance owner.

use std::cell::RefCell;

use ocelli_dicom::{
    ConformanceProjectionError, MAX_CONFORMANCE_INPUT_BYTES, ParseError, ParseLimits,
    ProjectedConformance, check_conformance_json_bounded, parse_part10_with_limits,
};
use wasm_bindgen::prelude::wasm_bindgen;

#[derive(Default)]
struct Lane {
    input: Option<(u32, Vec<u8>)>,
    serial: u32,
    report: Option<String>,
    stream: Option<ProjectedConformance>,
}

thread_local! {
    static CHECKS: RefCell<Lane> = RefCell::new(Lane::default());
}

fn with<T>(operation: impl FnOnce(&mut Lane) -> T) -> Option<T> {
    CHECKS.with(|lane| {
        lane.try_borrow_mut()
            .ok()
            .map(|mut lane| operation(&mut lane))
    })
}

fn pointer(bytes: &[u8]) -> u32 {
    bytes
        .first()
        .and_then(|first| u32::try_from(core::ptr::from_ref(first).addr()).ok())
        .unwrap_or(0)
}

fn store_report(checks: &mut Lane, report: String) -> Result<u32, String> {
    let len = u32::try_from(report.len()).map_err(|_| "report-budget")?;
    checks.report = Some(report);
    Ok(len)
}

#[wasm_bindgen]
pub fn checks_alloc(len: u32) -> u32 {
    with(|checks| {
        let Ok(size) = usize::try_from(len) else {
            return 0;
        };
        if size == 0
            || size > MAX_CONFORMANCE_INPUT_BYTES
            || checks.input.is_some()
            || checks.report.is_some()
            || checks.stream.is_some()
        {
            return 0;
        }
        let mut bytes = Vec::new();
        if bytes.try_reserve_exact(size).is_err() {
            return 0;
        }
        bytes.resize(size, 0);
        let address = pointer(&bytes);
        checks.serial = checks.serial.wrapping_add(1).max(1);
        checks.input = Some((checks.serial, bytes));
        address
    })
    .unwrap_or(0)
}

#[wasm_bindgen]
pub fn checks_ticket() -> u32 {
    with(|checks| checks.input.as_ref().map_or(0, |(ticket, _)| *ticket)).unwrap_or(0)
}

#[wasm_bindgen]
pub fn checks_part10(ticket: u32, len: u32) -> Result<u32, String> {
    with(|checks| {
        if checks
            .input
            .as_ref()
            .is_none_or(|(held, bytes)| *held != ticket || bytes.len() != len as usize)
        {
            return Err("staged".into());
        }
        let (_, bytes) = checks.input.take().ok_or("staged")?;
        let parsed = parse_part10_with_limits(
            &bytes,
            &ParseLimits {
                decoded_dataset_max: MAX_CONFORMANCE_INPUT_BYTES,
            },
        )
        .map_err(|error| {
            if error == ParseError::SizeLimit {
                "too-large"
            } else {
                "not-part10"
            }
        })?;
        drop(bytes);
        let report = check_conformance_json_bounded(&parsed, None).map_err(|_| "report-budget")?;
        store_report(checks, report)
    })
    .ok_or("staged")?
}

#[wasm_bindgen]
pub fn checks_start() -> bool {
    with(|checks| {
        if checks.input.is_some() || checks.report.is_some() || checks.stream.is_some() {
            return false;
        }
        checks.stream = Some(ProjectedConformance::default());
        true
    })
    .unwrap_or(false)
}

#[wasm_bindgen]
pub fn checks_observe(kind: u32, fragment: &[u8]) -> Result<bool, String> {
    with(|checks| {
        checks
            .stream
            .as_mut()
            .ok_or_else(|| "staged".to_owned())?
            .observe(kind, fragment)
            .map_err(|error| match error {
                ConformanceProjectionError::Budget => "report-budget".to_owned(),
                ConformanceProjectionError::Wire => "attribute".to_owned(),
            })
    })
    .ok_or("staged")?
}

#[wasm_bindgen]
pub fn checks_finish() -> Result<u32, String> {
    with(|checks| {
        let report = checks
            .stream
            .take()
            .ok_or("staged")?
            .finish()
            .map_err(|_| "report-budget")?;
        store_report(checks, report)
    })
    .ok_or("staged")?
}

#[wasm_bindgen]
pub fn checks_ptr() -> u32 {
    with(|checks| {
        checks
            .report
            .as_ref()
            .map_or(0, |text| pointer(text.as_bytes()))
    })
    .unwrap_or(0)
}

#[wasm_bindgen]
pub fn release_checks() -> u32 {
    with(|checks| {
        let had_owner = checks.report.take().is_some()
            | checks.stream.take().is_some()
            | checks.input.take().is_some();
        u32::from(had_owner)
    })
    .unwrap_or(0)
}
