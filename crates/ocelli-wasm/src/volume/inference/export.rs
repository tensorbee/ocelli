//! Browser-side source geometry and DICOM encoding for a committed GPU mask.

use std::num::NonZeroU32;
use std::time::{Duration, UNIX_EPOCH};

use ocelli_dicom::{
    AnnotationAlgorithm, AnnotationProvenance, BinarySegExport, BinarySegExportFrame,
    BinarySegExportSegment, PromptedSegProvenance, write_prompted_binary_seg,
};
use wasm_bindgen::JsCast as _;

use super::super::prompt_sources::FixedString;
use super::{held_source, with_worker};

const SOURCE: &str = "prompt-export-source";
const BUDGET: &str = "seg-export-budget";
const STALE: &str = "gpu-inference-stale";
const EXPORT_BYTES: usize = 128 * 1024 * 1024;

pub(crate) struct ExportProvenance {
    pub(crate) model_name: String,
    pub(crate) model_version: String,
    pub(crate) operator: String,
    pub(crate) model_sha256: String,
    pub(crate) prompt_kind: u32,
    pub(crate) coordinates: [u32; 4],
    pub(crate) propagate: bool,
    pub(crate) created_seconds: u64,
    pub(crate) sop_uid: String,
    pub(crate) series_uid: String,
    pub(crate) dimension_uid: String,
}

impl ExportProvenance {
    pub(crate) fn read(
        text: &js_sys::Array,
        prompt: &[u32],
        propagate: bool,
        created_seconds: u64,
    ) -> Option<Self> {
        let &[prompt_kind, x0, y0, x1, y1] = prompt else {
            return None;
        };
        if text.length() != 7 {
            return None;
        }
        let field = |index| {
            let value = text.get(index).dyn_into::<js_sys::JsString>().ok()?;
            (value.length() <= 128).then(|| value.as_string()).flatten()
        };
        Some(Self {
            model_name: field(0)?,
            model_version: field(1)?,
            operator: field(2)?,
            model_sha256: field(3)?,
            sop_uid: field(4)?,
            series_uid: field(5)?,
            dimension_uid: field(6)?,
            prompt_kind,
            coordinates: [x0, y0, x1, y1],
            propagate,
            created_seconds,
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ExportReadback {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) layers: u32,
    pub(crate) first_slice: u32,
    pub(crate) bytes_per_row: u32,
    pub(crate) bytes: usize,
}

impl ExportReadback {
    pub(crate) fn for_mask(
        width: u32,
        height: u32,
        layers: u32,
        first_slice: u32,
        max_gpu_buffer: u64,
    ) -> Result<Self, &'static str> {
        let bytes_per_row = width
            .checked_mul(4)
            .and_then(|size| size.checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT))
            .ok_or(BUDGET)?;
        let bytes = u64::from(bytes_per_row)
            .checked_mul(u64::from(height))
            .and_then(|plane| plane.checked_mul(u64::from(layers)))
            .filter(|bytes| *bytes <= max_gpu_buffer)
            .and_then(|bytes| usize::try_from(bytes).ok())
            .filter(|bytes| *bytes != 0 && *bytes <= EXPORT_BYTES / 2)
            .ok_or(BUDGET)?;
        Ok(Self {
            width,
            height,
            layers,
            first_slice,
            bytes_per_row,
            bytes,
        })
    }
}

pub(crate) fn write_export(
    viewport: u32,
    handle: u32,
    seed: u32,
    layout: ExportReadback,
    mapped: &[u8],
    provenance: &ExportProvenance,
) -> Result<Vec<u8>, &'static str> {
    if mapped.len() != layout.bytes {
        return Err(BUDGET);
    }
    with_worker(|worker| {
        let source = held_source(worker, viewport, handle).ok_or(STALE)?;
        let sources = source.prompt_export_sources.as_deref().ok_or(SOURCE)?;
        let seed_source = sources
            .get(usize::try_from(seed).map_err(|_| SOURCE)?)
            .ok_or(SOURCE)?;
        let seed_source_uid = seed_source.instance.text();
        let base = seed_source;

        let width = usize::try_from(layout.width).map_err(|_| BUDGET)?;
        let height = usize::try_from(layout.height).map_err(|_| BUDGET)?;
        let pixels_per_layer = width.checked_mul(height).ok_or(BUDGET)?;
        let layers = usize::try_from(layout.layers).map_err(|_| BUDGET)?;
        let bytes_per_row = usize::try_from(layout.bytes_per_row).map_err(|_| BUDGET)?;
        let first = usize::try_from(layout.first_slice).map_err(|_| SOURCE)?;
        let last = first.checked_add(layers).ok_or(SOURCE)?;
        if last > sources.len()
            || pixels_per_layer == 0
            || (provenance.propagate && (first != 0 || last != sources.len()))
        {
            return Err(SOURCE);
        }
        let pixel_count = pixels_per_layer.checked_mul(layers).ok_or(BUDGET)?;
        let used = layout
            .bytes
            .checked_mul(2)
            .and_then(|bytes| bytes.checked_add(pixel_count.checked_mul(size_of::<u16>())?))
            .and_then(|bytes| {
                bytes.checked_add(
                    sources
                        .len()
                        .checked_mul(size_of::<BinarySegExportFrame<'_>>())?,
                )
            })
            .ok_or(BUDGET)?;
        // Budget for another copy of the final artifact at the wasm boundary.
        let budget = EXPORT_BYTES.checked_sub(used).ok_or(BUDGET)? / 2;
        let visible_row_bytes = width.checked_mul(4).ok_or(BUDGET)?;
        let mut labels = Vec::new();
        labels.try_reserve_exact(pixel_count).map_err(|_| BUDGET)?;
        for row in mapped.chunks_exact(bytes_per_row) {
            for pixel in row.get(..visible_row_bytes).ok_or(BUDGET)?.chunks_exact(4) {
                labels.push(u16::from(pixel.last().is_some_and(|&alpha| alpha > 0)));
            }
        }
        if labels.len() != pixel_count {
            return Err(BUDGET);
        }
        let (mut lossy, mut ratio, mut method) = (false, None, None);
        let mut frames = Vec::new();
        frames
            .try_reserve_exact(sources.len())
            .map_err(|_| BUDGET)?;
        let mut grids = labels.chunks_exact(pixels_per_layer);
        for (index, meta) in sources.iter().enumerate() {
            let sop_class_uid = meta.class.text();
            let sop_instance_uid = meta.instance.text();
            if meta.study.text() != base.study.text() || meta.series.text() != base.series.text() {
                return Err(SOURCE);
            }
            let grid = if (first..last).contains(&index) {
                grids.next().ok_or(BUDGET)?
            } else {
                &[]
            };
            // All source planes feed the model, including those with no
            // output foreground or outside a one-slice mask.
            lossy |= meta.lossy;
            for (retained, declared) in [
                (&mut ratio, meta.ratio.as_ref().map(FixedString::text)),
                (&mut method, meta.method.as_ref().map(FixedString::text)),
            ] {
                if let Some(value) = declared
                    && *retained.get_or_insert(value) != value
                {
                    return Err("seg-export-source-loss-history");
                }
            }
            frames.push(BinarySegExportFrame {
                geometry: &meta.geometry,
                frame_of_reference_uid: &source.frame_of_reference.0,
                sop_class_uid,
                sop_instance_uid,
                frame_number: meta.explicit_frame.then_some(NonZeroU32::MIN),
                labels: grid,
            });
        }
        let [x0, y0, x1, y1] = provenance.coordinates;
        let tool = match provenance.prompt_kind {
            0 => "Point",
            1 => "Box",
            _ => return Err("seg-export-provenance"),
        };
        let seconds = Duration::from_secs(provenance.created_seconds);
        let created = UNIX_EPOCH
            .checked_add(seconds)
            .ok_or("seg-export-content-time")?;
        let segments = [BinarySegExportSegment {
            number: 1,
            label: "Prompted mask",
            cielab: Some([65535, 32896, 32896]),
        }];
        let input = BinarySegExport {
            study_instance_uid: base.study.text(),
            source_series_instance_uid: base.series.text(),
            sop_instance_uid: &provenance.sop_uid,
            series_instance_uid: &provenance.series_uid,
            dimension_organization_uid: &provenance.dimension_uid,
            content_created_at: created,
            source_lossy: lossy,
            source_lossy_ratio: ratio,
            source_lossy_method: method,
            segments: &segments,
            frames: &frames,
        };
        let annotation = AnnotationProvenance {
            tool,
            engine_version: env!("CARGO_PKG_VERSION"),
            operator: &provenance.operator,
            algorithm: Some(AnnotationAlgorithm {
                name: &provenance.model_name,
                version: Some(&provenance.model_version),
            }),
        };
        write_prompted_binary_seg(
            &input,
            &PromptedSegProvenance {
                annotation,
                model_sha256: &provenance.model_sha256,
                seed: [x0, y0, seed],
                end: [x1, y1],
                seed_source_uid,
                propagate: provenance.propagate,
            },
            budget,
        )
        .map(|result| result.bytes)
        .map_err(|error| match error {
            ocelli_dicom::BinarySegWriteError::Budget => BUDGET,
            ocelli_dicom::BinarySegWriteError::Empty => "seg-export-empty",
            ocelli_dicom::BinarySegWriteError::Provenance => "seg-export-provenance",
            ocelli_dicom::BinarySegWriteError::LossHistory => "seg-export-source-loss-history",
            _ => SOURCE,
        })
    })
    .unwrap_or(Err(STALE))
}
