//! F-330. The synchronous document module.
//!
//! The TypeScript document functions serialize their logical input, call one
//! export here, and parse the result. Every string that reaches this module
//! is a JSON value. Pixels are separate byte slices, because a raster never
//! enters a JSON document.
//!
//! Every export returns `None` for a refusal and never panics. A malformed
//! input is a refusal, not a trap: the module is instantiated once and a
//! panic would poison it for every later call, HLD section 23.

use wasm_bindgen::prelude::wasm_bindgen;

use ocelli_dicom::documents::{
    ContentItem, KeyObjectRequest, KeyReference, RenderedSecondaryCapture, ReportSource,
    SecondaryCaptureRequest, TidSource, read_key_object, read_key_objects, read_secondary_capture,
    read_tid1500, read_tid1500_groups, write_key_object, write_key_objects,
    write_rendered_secondary_capture, write_secondary_capture, write_tid1500, write_tid1500_groups,
};

fn parse<T: serde::de::DeserializeOwned>(json: &str) -> Option<T> {
    serde_json::from_str(json).ok()
}

fn encode<T: serde::Serialize>(value: &T) -> Option<String> {
    serde_json::to_string(value).ok()
}

#[wasm_bindgen]
pub fn doc_write_tid1500(
    items: &str,
    source: &str,
    series_instance: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    let items: Vec<ContentItem> = parse(items)?;
    let source: TidSource = parse(source)?;
    write_tid1500(&items, &source, series_instance, sop_instance)
}

#[wasm_bindgen]
pub fn doc_read_tid1500(bytes: &[u8]) -> Option<String> {
    let items = read_tid1500(bytes)?;
    encode(&items)
}

#[wasm_bindgen]
pub fn doc_write_tid1500_groups(
    groups: &str,
    source: &str,
    series_instance: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    let groups: Vec<ContentItem> = parse(groups)?;
    let source: ReportSource = parse(source)?;
    write_tid1500_groups(&groups, &source, series_instance, sop_instance)
}

#[wasm_bindgen]
pub fn doc_read_tid1500_groups(bytes: &[u8]) -> Option<String> {
    let groups = read_tid1500_groups(bytes)?;
    encode(&groups)
}

#[wasm_bindgen]
pub fn doc_write_key_object(request: &str) -> Option<Vec<u8>> {
    let request: KeyObjectRequest = parse(request)?;
    write_key_object(&request)
}

#[wasm_bindgen]
pub fn doc_read_key_object(bytes: &[u8]) -> Option<String> {
    let document = read_key_object(bytes)?;
    encode(&document)
}

#[wasm_bindgen]
pub fn doc_write_key_objects(
    references: &str,
    source: &str,
    series_instance: &str,
    sop_instance: &str,
) -> Option<Vec<u8>> {
    let references: Vec<KeyReference> = parse(references)?;
    let source: ReportSource = parse(source)?;
    write_key_objects(&references, &source, series_instance, sop_instance)
}

#[wasm_bindgen]
pub fn doc_read_key_objects(bytes: &[u8]) -> Option<String> {
    let document = read_key_objects(bytes)?;
    encode(&document)
}

#[wasm_bindgen]
pub fn doc_write_secondary_capture(request: &str, pixels: &[u8]) -> Option<Vec<u8>> {
    let request: SecondaryCaptureRequest = parse(request)?;
    write_secondary_capture(&request, pixels)
}

#[wasm_bindgen]
pub fn doc_read_secondary_capture(bytes: &[u8]) -> Option<Vec<u8>> {
    read_secondary_capture(bytes)
}

#[wasm_bindgen]
pub fn doc_write_rendered_secondary_capture(capture: &str, pixels: &[u8]) -> Option<Vec<u8>> {
    let capture: RenderedSecondaryCapture = parse(capture)?;
    write_rendered_secondary_capture(&capture, pixels)
}
