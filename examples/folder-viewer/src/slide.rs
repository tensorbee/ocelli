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

pub(crate) mod blend;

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
    channels_limited: bool,
    blend: Option<blend::Inventory>,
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

#[derive(Clone)]
enum Colour {
    Grey,
    Missing,
    Pending(String),
    Refused,
    Applied(Arc<IccTransform>),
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
    ) -> Result<serde_json::Value, Error> {
        self.prune();
        let reservation = self.pending.get(nonce).ok_or(Error::NotFound)?;
        if !Arc::ptr_eq(ticket, &reservation.ticket) {
            return Err(Error::Scope);
        }
        self.pending.remove(nonce);
        let source = completed?;
        let opened = serde_json::json!({
            "size": source.size()?,
            "frameOfReferenceUid": source.frame_of_reference_uid(),
            "channels": source.blend.as_ref().map_or(&[][..], blend::Inventory::channels),
            "channelsLimited": source.channels_limited,
        });
        self.live.insert(nonce.to_owned(), source);
        Ok(opened)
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
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn annotation_matrix(&self, study: &str, sop: &str) -> Option<[u32; 2]> {
        let first = self.pyramid.levels.first()?;
        // Restrict this projection to the unshifted finest total pixel matrix.
        (self.pyramid.identity.study_uid == study
            && first
                .instances
                .iter()
                .any(|item| item.matrix_source_uid() == sop))
        .then_some(first.size)
    }

    pub(crate) fn frame_of_reference_uid(&self) -> &str {
        &self.pyramid.identity.frame_of_reference_uid
    }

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
        let (anchor_level, instance) = pyramid
            .levels
            .iter()
            .find_map(|level| {
                level
                    .instances
                    .iter()
                    .find(|candidate| supported(candidate))
                    .map(|candidate| (level, candidate))
            })
            .ok_or(Error::Invalid)?;
        let tile = instance.tile(1).ok_or(Error::Invalid)?;
        let path = tile.optical_path.to_owned();
        let samples = instance.native_samples().ok_or(Error::Invalid)?;
        let target_focus = instance.focus_um(tile, anchor_level.origin[2]);
        let computed = matches!(tile.focal_plane, ocelli_dicom::SlideFocalPlane::Ordinal(_));
        let eligible: std::collections::BTreeSet<_> = pyramid
            .levels
            .iter()
            .flat_map(|level| &level.instances)
            .filter(|candidate| {
                candidate.native_samples().is_some_and(|other| {
                    other == samples || (blend::mono(other) && blend::mono(samples))
                }) && candidate
                    .tile_size()
                    .into_iter()
                    .all(|axis| axis <= TILE_MAX)
                    && candidate.same_optical_path(instance, &path)
            })
            .map(|candidate| candidate.instance_uid().to_owned())
            .collect();
        let geometry = pyramid
            .levels
            .iter()
            .map(|level| {
                let offset = level_offset(finest, level)?;
                let focus = level
                    .instances
                    .iter()
                    .filter(|candidate| eligible.contains(candidate.instance_uid()))
                    .filter_map(|candidate| {
                        candidate.matching_focus(&path, target_focus, level.origin[2], computed)
                    })
                    .min_by(|a, b| {
                        (a - target_focus)
                            .abs()
                            .total_cmp(&(b - target_focus).abs())
                            .then_with(|| a.total_cmp(b))
                    });
                Ok((offset, focus))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let metadata_url = format!(
            "{}/studies/{study}/series/{series}/metadata",
            studies.trim_end_matches('/')
        );
        let mut profiles = BTreeMap::new();
        let mut profile_bytes = 0;
        let mut blend = blend::Inventory::discover(&pyramid);
        let channels_limited = blend.as_ref().map_or_else(
            || blend::multiple_mono_paths(&pyramid),
            blend::Inventory::limited,
        );
        for (index, level) in pyramid.levels.iter_mut().enumerate() {
            for candidate in &mut level.instances {
                let (path_profiles, palettes) = candidate.take_optical_colour();
                let sop = candidate.instance_uid();
                if eligible.contains(sop) {
                    let samples = candidate.native_samples();
                    // Mono authored colour belongs to the optional composite.
                    let attribute = path_profiles
                        .get(&path)
                        .filter(|_| samples == Some(SlideSamples::Rgb8));
                    let colour =
                        declare_colour(attribute, samples, &metadata_url, &mut profile_bytes);
                    profiles.insert(sop.to_owned(), colour);
                }
                if let Some(blend) = &mut blend {
                    blend.take_source(
                        index,
                        sop,
                        path_profiles,
                        palettes,
                        &metadata_url,
                        &mut profile_bytes,
                    );
                }
            }
        }
        if let Some(blend) = &mut blend {
            blend.settle_declarations();
        }
        Ok(Self {
            pyramid,
            geometry,
            path,
            channels_limited,
            blend,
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

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn correlation_plane(
        &self,
        level: usize,
    ) -> Option<ocelli_viewport::correlation::SlidePlane> {
        let input = self.pyramid.levels.get(level)?;
        let &(offset, focus) = self.geometry.get(level)?;
        let [x, y, _] = input.origin;
        Some(ocelli_viewport::correlation::SlidePlane {
            size: input.size,
            spacing_mm: input.spacing_mm,
            display_origin: offset,
            display_scale: input.downsample,
            origin_xy_mm: [x, y],
            focus_um: focus?,
            direction: input.orientation,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn correlation_coverage(
        &self,
        index: usize,
        pixel: [f64; 2],
        rendered_tile: Option<(&str, u32)>,
    ) -> bool {
        let Some(level) = self.pyramid.levels.get(index) else {
            return false;
        };
        let Some(&(offset, Some(focus))) = self.geometry.get(index) else {
            return false;
        };
        let camera = Camera {
            origin: pixel,
            viewport: [1.0, 1.0],
            scale: 1.0,
            density: 1.0,
        };
        self.plan_level(index, level, offset, focus, &camera)
            .is_ok_and(|plan| {
                let [x, y] = pixel;
                plan.tiles.iter().any(|tile| {
                    let [left, top] = tile.origin;
                    let [width, height] = tile.extent;
                    rendered_tile.is_none_or(|(sop, frame)| sop == tile.sop && frame == tile.frame)
                        && (left..left + width).contains(&x)
                        && (top..top + height).contains(&y)
                })
            })
    }

    pub(crate) fn plan(&self, camera: Camera) -> Result<Plan<'_>, Error> {
        check_camera(&camera)?;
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
        let [left, top, right, bottom] = window_bounds(level, offset, camera);
        let [offset_x, offset_y] = offset;
        let [scale_x, scale_y] = level.downsample;
        let mut tiles = Vec::new();
        let mut profiles = Vec::new();
        for instance in &level.instances {
            if !self.profiles.contains_key(instance.instance_uid()) {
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
        settle_colour(current, reply, &mut self.profile_bytes);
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
        let raw = frame_body(instance, frame, body, content_type, studies, &self.pyramid)?;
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
        self.cache(sop, frame, Arc::clone(&pixels))?;
        Ok(pixels)
    }

    fn cache(&mut self, sop: &str, frame: u32, pixels: Arc<[u8]>) -> Result<(), Error> {
        let result = self.frames.insert((sop.to_owned(), frame), Pixels(pixels));
        if result.refused.is_some() {
            return Err(Error::Budget);
        }
        Ok(())
    }

    pub(crate) fn blend_plan(&mut self, request: blend::PlanRequest) -> Result<Vec<u8>, Error> {
        check_camera(&request.camera)?;
        let blend = self.blend.as_mut().ok_or(Error::Scope)?;
        let settings = blend.selection(request.revision, request.channels)?;
        let pixel_scale = request.camera.scale * request.camera.density;
        let levels = &self.pyramid.levels;
        let admits = |index| blend.supports(index, &settings);
        let start = levels
            .iter()
            .enumerate()
            .rposition(|(index, level)| {
                admits(index)
                    && level
                        .downsample
                        .iter()
                        .all(|step| step * pixel_scale <= 1.0)
            })
            .or_else(|| (0..levels.len()).find(|index| admits(*index)))
            .ok_or(Error::Scope)?;
        for (index, (level, &(offset, _))) in
            levels.iter().zip(&self.geometry).enumerate().skip(start)
        {
            if !blend.supports(index, &settings) {
                continue;
            }
            match blend.plan(
                request.revision,
                index,
                level,
                offset,
                &request.camera,
                &settings,
            ) {
                Ok(plan) => {
                    let bytes = serde_json::to_vec(&plan).map_err(|_| Error::Invalid)?;
                    blend.active = Some(plan);
                    return Ok(bytes);
                }
                Err(Error::Budget) => {}
                Err(error) => return Err(error),
            }
        }
        Err(Error::Budget)
    }

    pub(crate) fn blend_profile(
        &mut self,
        sop: &str,
        channel: usize,
        reply: Option<(&[u8], &str)>,
    ) -> Result<&'static str, Error> {
        let paint = self
            .blend
            .as_mut()
            .and_then(|blend| blend.paint_mut(sop, channel))
            .ok_or(Error::Scope)?;
        let blend::Paint::Palette { profile, .. } = paint else {
            return Err(Error::Scope);
        };
        settle_colour(profile, reply, &mut self.profile_bytes);
        Ok(profile.status())
    }

    pub(crate) fn blend_input(
        &mut self,
        revision: u64,
        group: usize,
        index: usize,
        reply: Option<(&[u8], &str)>,
        studies: &str,
    ) -> Result<bool, Error> {
        let blend = self.blend.as_ref().ok_or(Error::Scope)?;
        let input = blend
            .group(revision, group)
            .and_then(|group| group.frames.get(index))
            .ok_or(Error::Scope)?;
        let paint = blend.paint(&input.sop, input.channel).ok_or(Error::Scope)?;
        if !paint.usable() {
            return Err(Error::Scope);
        }
        let key = (input.sop.clone(), input.frame);
        let Some((body, content_type)) = reply else {
            return Ok(self.frames.get(&key).is_some());
        };
        let instance = self
            .pyramid
            .levels
            .iter()
            .flat_map(|level| &level.instances)
            .find(|instance| instance.instance_uid() == input.sop)
            .ok_or(Error::Scope)?;
        let raw = frame_body(
            instance,
            input.frame,
            body,
            content_type,
            studies,
            &self.pyramid,
        )?;
        if self.frames.get(&key).is_none() {
            self.cache(&key.0, key.1, Arc::from(raw))?;
        }
        Ok(true)
    }

    pub(crate) fn blend_work(&mut self, revision: u64, index: usize) -> Result<blend::Work, Error> {
        let blend = self.blend.as_ref().ok_or(Error::Scope)?;
        let group = blend.group(revision, index).ok_or(Error::Scope)?;
        let [width, height] = group.nominal;
        let count = usize::try_from(width * height).map_err(|_| Error::Budget)?;
        let sources = group
            .frames
            .iter()
            .filter_map(|input| {
                let paint = blend
                    .paint(&input.sop, input.channel)
                    .filter(|paint| paint.usable())?;
                let frame = self.frames.get(&(input.sop.clone(), input.frame))?;
                Some((Arc::clone(&frame.0), input.clone(), paint.clone()))
            })
            .collect();
        Ok(blend::Work {
            count,
            wanted: group.wanted,
            sources,
        })
    }
}

fn settle_colour(current: &mut Colour, reply: Option<(&[u8], &str)>, resident: &mut usize) {
    if let Colour::Pending(url) = current {
        let payload = reply
            .and_then(|(bytes, media)| ocelli_dicom::native_slide_profile(bytes, media, url).ok());
        *current = payload.map_or(Colour::Refused, |bytes| compile_colour(bytes, resident));
    }
}

fn check_camera(camera: &Camera) -> Result<(), Error> {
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
    Ok(())
}

fn window_bounds(level: &SlideLevel, offset: [f64; 2], camera: &Camera) -> [u32; 4] {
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
    [left, top, right, bottom]
}

fn frame_body<'a>(
    instance: &SlideInstance,
    frame: u32,
    body: &'a [u8],
    content_type: &str,
    studies: &str,
    pyramid: &SlidePyramid,
) -> Result<&'a [u8], Error> {
    let [width, height] = instance.tile_size();
    let pixels = usize::try_from(width * height).map_err(|_| Error::Budget)?;
    let size = pixels * components(instance)?;
    let identity = &pyramid.identity;
    let sop = instance.instance_uid();
    let location = format!(
        "{}/studies/{}/series/{}/instances/{sop}/frames/{frame}",
        studies.trim_end_matches('/'),
        identity.study_uid,
        identity.series_uid,
    );
    ocelli_dicom::native_slide_frame(body, content_type, &location, size)
        .map_err(|_| Error::Invalid)
}

fn declare_colour(
    attribute: Option<&MetadataElement>,
    samples: Option<SlideSamples>,
    metadata_url: &str,
    resident: &mut usize,
) -> Colour {
    let Some(element) = attribute else {
        return if samples.is_some_and(blend::mono) {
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
    Colour::Applied(Arc::new(transform))
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn matrix_index(rounded: f64) -> u32 {
    // The caller already rounded toward the outside of the viewport.
    // Saturation clips bounds that extend beyond addressable matrix pixels.
    rounded.clamp(0.0, f64::from(u32::MAX)) as u32
}

fn supported(instance: &SlideInstance) -> bool {
    instance.native_samples().is_some()
        && instance
            .tile_size()
            .into_iter()
            .all(|axis| axis <= TILE_MAX)
}

fn components(instance: &SlideInstance) -> Result<usize, Error> {
    match instance.native_samples() {
        Some(SlideSamples::Grey8) => Ok(1),
        Some(SlideSamples::Grey16) => Ok(2),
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

#[cfg(test)]
#[path = "slide/blend_tests.rs"]
mod blend_tests;
