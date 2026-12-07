//! Independent remote WFM1 owner, populated by the selected decode parse.

use std::cell::RefCell;
use std::num::NonZeroU32;

use ocelli_dicom::{ProjectedWaveform, write_waveform_record};
use wasm_bindgen::prelude::wasm_bindgen;

#[derive(Default)]
struct Owner {
    source: Option<ProjectedWaveform>,
    record: Option<Vec<u8>>,
}

thread_local! {
    static WAVEFORM: RefCell<Owner> = RefCell::new(Owner::default());
}

fn with<T>(operation: impl FnOnce(&mut Owner) -> T) -> Option<T> {
    WAVEFORM.with(|owner| {
        owner
            .try_borrow_mut()
            .ok()
            .map(|mut owner| operation(&mut owner))
    })
}

#[wasm_bindgen]
pub fn waveform_start() -> bool {
    with(|owner| {
        if owner.source.is_some() || owner.record.is_some() {
            return false;
        }
        owner.source = Some(ProjectedWaveform::default());
        true
    })
    .unwrap_or(false)
}

#[wasm_bindgen]
pub fn waveform_feed(kind: u32, tag: u32, bytes: &[u8]) -> Result<bool, String> {
    with(|owner| {
        owner
            .source
            .as_mut()
            .ok_or("waveform-none")?
            .receive(kind, tag, bytes)?;
        Ok(true)
    })
    .ok_or("waveform-none")?
}

#[wasm_bindgen]
pub fn waveform_finish(parse_count: u32, big_endian: bool) -> Result<u32, String> {
    with(|owner| {
        let waveform = owner
            .source
            .take()
            .ok_or("waveform-none")?
            .read(big_endian)?;
        // The source parser runs once in the ordinary module and this
        // projection never enters a second parser.
        let count = NonZeroU32::new(parse_count)
            .filter(|count| count.get() == 1)
            .ok_or("waveform-record")?;
        let record = write_waveform_record(&waveform, Some(count)).map_err(|error| error.code())?;
        const MAX_BYTES: usize = 64 * 1024 * 1024;
        if record.capacity() > MAX_BYTES {
            return Err("waveform-too-large".into());
        }
        let length = u32::try_from(record.len()).map_err(|_| "waveform-too-large")?;
        owner.record = Some(record);
        Ok(length)
    })
    .ok_or("waveform-none")?
}

#[wasm_bindgen]
pub fn waveform_ptr() -> u32 {
    with(|owner| {
        owner
            .record
            .as_ref()
            .and_then(|record| u32::try_from(record.as_ptr().addr()).ok())
            .unwrap_or(0)
    })
    .unwrap_or(0)
}

#[wasm_bindgen]
pub fn release_waveform() -> u32 {
    with(|owner| u32::from(owner.source.take().is_some() | owner.record.take().is_some()))
        .unwrap_or(0)
}
