//! Frame-bound physical point requests for the mixed Compare view.

use crate::held::Viewer;
use ocelli_core::Pt;
use ocelli_viewport::correlation::Registration;
use serde::Deserialize;
use serde_json::{Value, json};

pub(crate) const BODY_CAP: usize = 4096;

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Request {
    SlidePoint {
        slide: String,
        level: usize,
        pixel: [f64; 2],
        sop: String,
        frame: u32,
    },
    SlidePixel {
        slide: String,
        level: usize,
        point: [f64; 3],
    },
    Validate {
        slide: String,
        volume_frame: String,
        registration: Registration,
    },
    Project {
        slide: String,
        volume_frame: String,
        registration: Registration,
        from_slide: bool,
        point: [f64; 3],
    },
}

impl Request {
    fn slide(&self) -> &str {
        match self {
            Self::SlidePoint { slide, .. }
            | Self::SlidePixel { slide, .. }
            | Self::Validate { slide, .. }
            | Self::Project { slide, .. } => slide,
        }
    }
}

pub(crate) fn reply(viewer: &Viewer, body: &[u8]) -> Option<Value> {
    let request: Request = serde_json::from_slice(body).ok()?;
    let mut slides = viewer.slides.lock().ok()?;
    let source = slides.get(request.slide()).ok()?;
    match request {
        Request::SlidePoint {
            level,
            pixel,
            sop,
            frame,
            ..
        } => {
            let point = source.correlation_plane(level)?.point(pixel)?;
            source
                .correlation_coverage(level, pixel, Some((&sop, frame)))
                .then(|| json!({ "point": [point.x, point.y, point.z] }))
        }
        Request::SlidePixel {
            level,
            point: [x, y, z],
            ..
        } => {
            let pixel = source.correlation_plane(level)?.pixel(Pt::new(x, y, z))?;
            source
                .correlation_coverage(level, pixel, None)
                .then(|| json!({ "pixel": pixel }))
        }
        Request::Validate {
            volume_frame,
            registration,
            ..
        } => {
            if !crate::dicomweb::is_valid_uid(&volume_frame) {
                return None;
            }
            registration.bind(source.frame_of_reference_uid(), &volume_frame)?;
            Some(json!({ "valid": true }))
        }
        Request::Project {
            volume_frame,
            registration,
            from_slide,
            point: [x, y, z],
            ..
        } => {
            if !crate::dicomweb::is_valid_uid(&volume_frame) {
                return None;
            }
            let transform = registration.bind(source.frame_of_reference_uid(), &volume_frame)?;
            let [x, y, z] = if from_slide {
                let point = transform.apply(Pt::new(x, y, z));
                [point.x, point.y, point.z]
            } else {
                let point = transform.inverse().apply(Pt::new(x, y, z));
                [point.x, point.y, point.z]
            };
            [x, y, z]
                .iter()
                .all(|value| value.is_finite())
                .then(|| json!({ "point": [x, y, z] }))
        }
    }
}
