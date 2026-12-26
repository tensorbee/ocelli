//! Bounded source sessions for DICOMweb whole-slide viewing.

use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

use ocelli_cache::{Budgeted, CacheTier, Lru};
use ocelli_dicom::{
    MetadataElement, MetadataValue, SlideInstance, SlideLevel, SlidePyramid, SlideSamples, VR,
};
use ocelli_pixel::{IccProfile, IccTransform, MAX_LOOKUP_PROFILE_BYTES};
use serde::{Deserialize, Serialize};

pub(crate) const METADATA_MAX: usize = 16 * 1024 * 1024;
pub(crate) const RESPONSE_MAX: usize = 4 * 1024 * 1024;
const SESSION_MAX: usize = 4;
const SESSION_IDLE: Duration = Duration::from_secs(30 * 60);
const RESERVATION_IDLE: Duration = Duration::from_secs(60);
const CACHE_BYTES: usize = 32 * 1024 * 1024;
const VISIBLE_MAX: usize = 256;
const TILE_MAX: u32 = 1024;
const PROFILE_BUDGET: usize = 16 * 1024 * 1024;
pub(crate) const PROFILE_RESPONSE_MAX: usize = MAX_LOOKUP_PROFILE_BYTES + 4096;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Error {
    Invalid,
    Scope,
    NotFound,
    Budget,
}

#[derive(Default)]
pub(crate) struct Sessions {
    live: BTreeMap<String, Session>,
    pending: BTreeMap<String, Reservation>,
}

struct Reservation {
    issued: Instant,
    ticket: Arc<()>,
    parsing: bool,
}

struct Pixels(Arc<[u8]>);

impl Budgeted for Pixels {
    fn bytes(&self) -> usize {
        self.0.len() + 256
    }
}

pub(crate) struct Session {
    pyramid: SlidePyramid,
    geometry: Vec<([f64; 2], Option<f64>)>,
    path: String,
    profiles: BTreeMap<String, Colour>,
    profile_bytes: usize,
    touched: Instant,
    frames: Lru<(String, u32), Pixels>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Camera {
    pub(crate) origin: [f64; 2],
    pub(crate) viewport: [f64; 2],
    pub(crate) scale: f64,
    pub(crate) density: f64,
}

#[derive(Serialize)]
pub(crate) struct Plan<'a> {
    pub(crate) level: usize,
    tiles: Vec<Tile<'a>>,
    profiles: Vec<ProfilePlan<'a>>,
}

enum Colour {
    Grey,
    Missing,
    Pending(String),
    Refused,
    Applied(Box<IccTransform>),
}

impl Colour {
    fn status(&self) -> &'static str {
        match self {
            Self::Grey => "grey",
            Self::Missing => "missing",
            Self::Pending(_) => "pending",
            Self::Refused => "refused",
            Self::Applied(_) => "applied",
        }
    }
}

#[derive(Serialize)]
struct ProfilePlan<'a> {
    sop: &'a str,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    uri: Option<&'a str>,
}

#[derive(Serialize)]
struct Tile<'a> {
    sop: &'a str,
    frame: u32,
    origin: [f64; 2],
    extent: [f64; 2],
    clip: [u32; 2],
    nominal: [u32; 2],
    components: usize,
}

impl Sessions {
    fn prune(&mut self) {
        self.live
            .retain(|_, source| source.touched.elapsed() < SESSION_IDLE);
        self.pending
            .retain(|_, reservation| reservation.issued.elapsed() < RESERVATION_IDLE);
    }

    pub(crate) fn reserve(&mut self, nonce: &str) -> Result<(), Error> {
        self.prune();
        if self.live.contains_key(nonce) || self.pending.contains_key(nonce) {
            return Err(Error::Scope);
        }
        if self.live.len() + self.pending.len() >= SESSION_MAX {
            return Err(Error::Budget);
        }
        self.pending.insert(
            nonce.to_owned(),
            Reservation {
                issued: Instant::now(),
                ticket: Arc::new(()),
                parsing: false,
            },
        );
        Ok(())
    }

    pub(crate) fn begin(&mut self, nonce: &str) -> Result<Arc<()>, Error> {
        self.prune();
        let reservation = self.pending.get_mut(nonce).ok_or(Error::NotFound)?;
        if reservation.parsing {
            return Err(Error::Scope);
        }
        reservation.parsing = true;
        Ok(Arc::clone(&reservation.ticket))
    }

    pub(crate) fn finish(
        &mut self,
        nonce: &str,
        ticket: &Arc<()>,
        completed: Result<Session, Error>,
    ) -> Result<[u32; 2], Error> {
        self.prune();
        let reservation = self.pending.get(nonce).ok_or(Error::NotFound)?;
        if !Arc::ptr_eq(ticket, &reservation.ticket) {
            return Err(Error::Scope);
        }
        self.pending.remove(nonce);
        let source = completed?;
        let size = source.size()?;
        self.live.insert(nonce.to_owned(), source);
        Ok(size)
    }

    pub(crate) fn get(&mut self, nonce: &str) -> Result<&mut Session, Error> {
        self.prune();
        let source = self.live.get_mut(nonce).ok_or(Error::NotFound)?;
        source.touched = Instant::now();
        Ok(source)
    }

    pub(crate) fn close(&mut self, nonce: &str) {
        self.pending.remove(nonce);
        self.live.remove(nonce);
    }
}

impl Session {
    pub(crate) fn new(
        bytes: &[u8],
        study: &str,
        series: &str,
        studies: &str,
    ) -> Result<Self, Error> {
        let mut pyramid = ocelli_dicom::discover_slide_pyramid_json(bytes).map_err(|error| {
            use ocelli_dicom::SlidePyramidError::{Budget, DicomJson};
            match error {
                Budget | DicomJson(ocelli_dicom::SourceError::SizeLimit) => Error::Budget,
                _ => Error::Invalid,
            }
        })?;
        if pyramid.identity.study_uid != study || pyramid.identity.series_uid != series {
            return Err(Error::Scope);
        }
        let finest = pyramid.levels.first().ok_or(Error::Invalid)?;
        let instance = finest.instances.first().ok_or(Error::Invalid)?;
        let tile = instance.tile(1).ok_or(Error::Invalid)?;
        let path = tile.optical_path.to_owned();
        let samples = instance.native_samples().ok_or(Error::Invalid)?;
        let geometry = pyramid
            .levels
            .iter()
            .map(|level| {
                let offset = level_offset(finest, level)?;
                Ok((
                    offset,
                    level.matching_focus(instance, tile, finest.origin[2]),
                ))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        for instance in pyramid.levels.iter().flat_map(|level| &level.instances) {
            if instance.native_samples() != Some(samples)
                || instance.tile_size().into_iter().any(|axis| axis > TILE_MAX)
            {
                return Err(Error::Invalid);
            }
        }
        let eligible: std::collections::BTreeSet<_> = pyramid
            .levels
            .iter()
            .flat_map(|level| &level.instances)
            .filter(|candidate| candidate.same_optical_path(instance, &path))
            .map(|candidate| candidate.instance_uid().to_owned())
            .collect();
        let metadata_url = format!(
            "{}/studies/{study}/series/{series}/metadata",
            studies.trim_end_matches('/')
        );
        let mut profiles = BTreeMap::new();
        let mut profile_bytes = 0;
        for candidate in pyramid
            .levels
            .iter_mut()
            .flat_map(|level| &mut level.instances)
        {
            let attribute = candidate.take_optical_profile(&path);
            let sop = candidate.instance_uid();
            if eligible.contains(sop) {
                let colour = declare_colour(
                    attribute.as_ref(),
                    candidate.native_samples(),
                    &metadata_url,
                    &mut profile_bytes,
                );
                profiles.insert(sop.to_owned(), colour);
            }
        }
        Ok(Self {
            pyramid,
            geometry,
            path,
            profiles,
            profile_bytes,
            touched: Instant::now(),
            frames: Lru::new(CacheTier::Decoded, CACHE_BYTES),
        })
    }

    pub(crate) fn size(&self) -> Result<[u32; 2], Error> {
        self.pyramid
            .levels
            .first()
            .map(|level| level.size)
            .ok_or(Error::Invalid)
    }

    pub(crate) fn plan(&self, camera: Camera) -> Result<Plan<'_>, Error> {
        if !camera
            .origin
            .iter()
            .all(|axis| axis.is_finite() && axis.abs() <= 1e12)
            || !camera
                .viewport
                .iter()
                .all(|axis| (1.0..=8192.0).contains(axis))
            || !(1e-8..=256.0).contains(&camera.scale)
            || !(0.125..=4.0).contains(&camera.density)
        {
            return Err(Error::Invalid);
        }
        let pixel_scale = camera.scale * camera.density;
        let levels = &self.pyramid.levels;
        let chosen = levels
            .iter()
            .zip(&self.geometry)
            .rposition(|(level, (_, admitted))| {
                admitted.is_some()
                    && level
                        .downsample
                        .iter()
                        .all(|step| step * pixel_scale <= 1.0)
            })
            .unwrap_or(0);
        for (index, (level, &(offset, admitted))) in
            levels.iter().zip(&self.geometry).enumerate().skip(chosen)
        {
            let Some(focus) = admitted else {
                continue;
            };
            match self.plan_level(index, level, offset, focus, &camera) {
                Ok(plan) => return Ok(plan),
                Err(Error::Budget) => {}
                Err(error) => return Err(error),
            }
        }
        Err(Error::Budget)
    }

    fn plan_level<'a>(
        &'a self,
        index: usize,
        level: &'a SlideLevel,
        offset: [f64; 2],
        focus: f64,
        camera: &Camera,
    ) -> Result<Plan<'a>, Error> {
        let local = |origin: f64, offset: f64, length: f64, downsample: f64| {
            let start = (origin - offset) / downsample;
            let end = start + length / camera.scale / downsample;
            [matrix_index(start.floor()), matrix_index(end.ceil())]
        };
        let [x, y] = camera.origin;
        let [offset_x, offset_y] = offset;
        let [width, height] = camera.viewport;
        let [scale_x, scale_y] = level.downsample;
        let [left, right] = local(x, offset_x, width, scale_x);
        let [top, bottom] = local(y, offset_y, height, scale_y);
        let mut tiles = Vec::new();
        let mut profiles = Vec::new();
        let reference = self
            .pyramid
            .levels
            .first()
            .and_then(|level| level.instances.first())
            .ok_or(Error::Invalid)?;
        for instance in &level.instances {
            if !instance.same_optical_path(reference, &self.path) {
                continue;
            }
            let frames = instance
                .visible_frames(
                    [left, top, right, bottom],
                    &self.path,
                    focus,
                    level.origin[2],
                    VISIBLE_MAX - tiles.len(),
                )
                .map_err(|_| Error::Budget)?;
            let components = components(instance)?;
            if !frames.is_empty() {
                let sop = instance.instance_uid();
                let colour = self.profiles.get(sop).ok_or(Error::Scope)?;
                profiles.push(ProfilePlan {
                    sop,
                    status: colour.status(),
                    uri: match colour {
                        Colour::Pending(url) => Some(url),
                        _ => None,
                    },
                });
            }
            for frame in frames {
                let tile = instance.tile(frame).ok_or(Error::Invalid)?;
                let [column, row] = tile.origin;
                let [columns, rows] = tile.size;
                let origin = [
                    offset_x + f64::from(column) * scale_x,
                    offset_y + f64::from(row) * scale_y,
                ];
                let extent = [f64::from(columns) * scale_x, f64::from(rows) * scale_y];
                tiles.push(Tile {
                    sop: instance.instance_uid(),
                    frame,
                    origin,
                    extent,
                    clip: tile.size,
                    nominal: instance.tile_size(),
                    components,
                });
            }
        }
        Ok(Plan {
            level: index,
            tiles,
            profiles,
        })
    }

    pub(crate) fn settle_profile(
        &mut self,
        sop: &str,
        reply: Option<(&[u8], &str)>,
    ) -> Result<&'static str, Error> {
        let current = self.profiles.get_mut(sop).ok_or(Error::Scope)?;
        let Colour::Pending(url) = current else {
            return Ok(current.status());
        };
        let payload = reply
            .and_then(|(bytes, media)| ocelli_dicom::native_slide_profile(bytes, media, url).ok());
        *current = payload.map_or(Colour::Refused, |bytes| {
            compile_colour(bytes, &mut self.profile_bytes)
        });
        Ok(current.status())
    }

    pub(crate) fn cached(&mut self, sop: &str, frame: u32) -> Option<Arc<[u8]>> {
        self.frames
            .get(&(sop.to_owned(), frame))
            .map(|pixels| Arc::clone(&pixels.0))
    }

    pub(crate) fn admit(
        &mut self,
        sop: &str,
        frame: u32,
        body: &[u8],
        content_type: &str,
        studies: &str,
    ) -> Result<Arc<[u8]>, Error> {
        let instance = self
            .pyramid
            .levels
            .iter()
            .flat_map(|level| &level.instances)
            .find(|instance| instance.instance_uid() == sop)
            .ok_or(Error::Scope)?;
        let tile = instance.tile(frame).ok_or(Error::Scope)?;
        let colour = self.profiles.get(sop).ok_or(Error::Scope)?;
        if tile.optical_path != self.path || matches!(colour, Colour::Pending(_)) {
            return Err(Error::Scope);
        }
        let [width, height] = instance.tile_size();
        let pixels = usize::try_from(width * height).map_err(|_| Error::Budget)?;
        let size = pixels * components(instance)?;
        let identity = &self.pyramid.identity;
        let location = format!(
            "{}/studies/{}/series/{}/instances/{sop}/frames/{frame}",
            studies.trim_end_matches('/'),
            identity.study_uid,
            identity.series_uid
        );
        let raw = ocelli_dicom::native_slide_frame(body, content_type, &location, size)
            .map_err(|_| Error::Invalid)?;
        let pixels = match colour {
            Colour::Applied(transform) => {
                let mut converted = Vec::new();
                converted
                    .try_reserve_exact(raw.len())
                    .map_err(|_| Error::Budget)?;
                for rgb in raw.as_chunks::<3>().0 {
                    converted.extend_from_slice(&transform.rgb8(*rgb));
                }
                Arc::<[u8]>::from(converted)
            }
            _ => Arc::<[u8]>::from(raw),
        };
        let result = self
            .frames
            .insert((sop.to_owned(), frame), Pixels(Arc::clone(&pixels)));
        if result.refused.is_some() {
            return Err(Error::Budget);
        }
        Ok(pixels)
    }
}

fn declare_colour(
    attribute: Option<&MetadataElement>,
    samples: Option<SlideSamples>,
    metadata_url: &str,
    resident: &mut usize,
) -> Colour {
    let Some(element) = attribute else {
        return if samples == Some(SlideSamples::Grey8) {
            Colour::Grey
        } else {
            Colour::Missing
        };
    };
    if samples != Some(SlideSamples::Rgb8) || element.vr() != VR::OB {
        return Colour::Refused;
    }
    match element.value() {
        MetadataValue::Bytes(bytes) => compile_colour(bytes, resident),
        MetadataValue::InlineBinary(encoded) => encoded
            .decode_bounded(MAX_LOOKUP_PROFILE_BYTES)
            .map_or(Colour::Refused, |bytes| compile_colour(&bytes, resident)),
        MetadataValue::BulkDataUri(uri) if uri.as_str().len() <= 2048 => {
            ocelli_dicom::slide_profile_url(metadata_url, uri.as_str())
                .map_or(Colour::Refused, Colour::Pending)
        }
        _ => Colour::Refused,
    }
}

fn compile_colour(bytes: &[u8], resident: &mut usize) -> Colour {
    // PS3.3 C.8.12.5.1.4 invokes the embedded RGB input profile rules
    // of C.11.15.1.1. The general stack parser also accepts display profiles.
    if bytes.get(12..16) != Some(b"scnr") {
        return Colour::Refused;
    }
    let Ok(profile) = IccProfile::parse(bytes) else {
        return Colour::Refused;
    };
    let transform = IccTransform::from(profile);
    let bytes = transform.heap_bytes() + size_of::<IccTransform>();
    if bytes > PROFILE_BUDGET - *resident {
        return Colour::Refused;
    }
    *resident += bytes;
    Colour::Applied(Box::new(transform))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn matrix_index(rounded: f64) -> u32 {
    // The caller already rounded toward the outside of the viewport.
    // Saturation clips bounds that extend beyond addressable matrix pixels.
    rounded.clamp(0.0, f64::from(u32::MAX)) as u32
}

fn components(instance: &SlideInstance) -> Result<usize, Error> {
    match instance.native_samples() {
        Some(SlideSamples::Grey8) => Ok(1),
        Some(SlideSamples::Rgb8) => Ok(3),
        None => Err(Error::Invalid),
    }
}

fn level_offset(finest: &SlideLevel, level: &SlideLevel) -> Result<[f64; 2], Error> {
    let direction_bits = |orientation: [f64; 6]| orientation.map(|value| (value + 0.0).to_bits());
    if direction_bits(finest.orientation) != direction_bits(level.orientation) {
        return Err(Error::Invalid);
    }
    // Row direction advances the column coordinate. Z is expressed in micrometers.
    let delta = [
        level.origin[0] - finest.origin[0],
        level.origin[1] - finest.origin[1],
        (level.origin[2] - finest.origin[2]) / 1000.0,
    ];
    let [rx, ry, rz, cx, cy, cz] = finest.orientation;
    let [column_spacing, row_spacing] = finest.spacing_mm;
    let project = |direction: [f64; 3]| {
        direction
            .into_iter()
            .zip(delta)
            .map(|(a, b)| a * b)
            .sum::<f64>()
    };
    let offset = [
        project([rx, ry, rz]) / column_spacing,
        project([cx, cy, cz]) / row_spacing,
    ];
    if offset
        .iter()
        .any(|axis| !axis.is_finite() || axis.abs() > 1e12)
    {
        return Err(Error::Invalid);
    }
    Ok(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_invalidates_an_in_progress_admission() -> Result<(), Error> {
        let mut sessions = Sessions::default();
        let nonce = "00112233445566778899aabbccddeeff";
        sessions.reserve(nonce)?;
        let old = sessions.begin(nonce)?;
        assert!(matches!(sessions.begin(nonce), Err(Error::Scope)));
        sessions.close(nonce);
        assert!(matches!(sessions.begin(nonce), Err(Error::NotFound)));
        assert!(matches!(
            sessions.finish(nonce, &old, Err(Error::Invalid)),
            Err(Error::NotFound)
        ));
        sessions.reserve(nonce)?;
        let current = sessions.begin(nonce)?;
        assert!(matches!(
            sessions.finish(nonce, &old, Err(Error::Invalid)),
            Err(Error::Scope)
        ));
        assert!(matches!(
            sessions.finish(nonce, &current, Err(Error::Invalid)),
            Err(Error::Invalid)
        ));
        assert!(matches!(sessions.get(nonce), Err(Error::NotFound)));
        sessions.reserve(nonce)?;
        Ok(())
    }

    #[test]
    fn cache_evicts_by_recent_use_and_keys_by_sop() {
        let mut cache = Lru::new(CacheTier::Decoded, (2 + 256) * 2);
        let a = ("2.25.1".to_owned(), 1);
        let b = ("2.25.2".to_owned(), 1);
        let c = ("2.25.3".to_owned(), 1);
        assert!(
            cache
                .insert(a.clone(), Pixels([1, 2].into()))
                .refused
                .is_none()
        );
        assert!(
            cache
                .insert(b.clone(), Pixels([3, 4].into()))
                .refused
                .is_none()
        );
        assert_eq!(
            cache.get(&a).map(|entry| entry.0.as_ref()),
            Some(&[1, 2][..])
        );
        let admission = cache.insert(c.clone(), Pixels([5, 6].into()));
        assert_eq!(admission.evicted.first().map(|(key, _)| key), Some(&b));
        assert!(cache.get(&b).is_none());
        assert_eq!(
            cache.get(&c).map(|entry| entry.0.as_ref()),
            Some(&[5, 6][..])
        );
    }
}
