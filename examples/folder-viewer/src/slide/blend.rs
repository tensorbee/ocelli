//! Co-registered monochrome tile plans and native display composition.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use ocelli_core::Stored;
use ocelli_dicom::{MetadataElement, SlideInstance, SlideLevel, SlidePyramid, SlideSamples};
use ocelli_pixel::{IccTransform, PaletteColorLut, encode_srgb};
use serde::{Deserialize, Serialize};

use super::{Camera, Colour, Error, PROFILE_BUDGET, VISIBLE_MAX, declare_colour, window_bounds};

const MAX_CHANNELS: usize = 32;
const MAX_SELECTED: usize = 8;
const COLOURS: [[u8; 3]; 8] = [
    [255, 64, 0],
    [64, 255, 255],
    [185, 85, 255],
    [255, 215, 50],
    [80, 255, 90],
    [255, 90, 160],
    [120, 160, 255],
    [255, 255, 255],
];

#[derive(Serialize)]
pub(super) struct Channel {
    name: String,
    colour: [u8; 3],
    authored: bool,
}

type Paints = BTreeMap<String, Paint>;

pub(super) struct Inventory {
    channels: Vec<Channel>,
    // The first resolution declaring a path supplies its acquisition evidence.
    sources: BTreeMap<String, Paints>,
    eligible: Vec<BTreeSet<(String, usize)>>,
    level_focus: Vec<f64>,
    limited: bool,
    pub(super) active: Option<CompositePlan>,
}

#[derive(Clone)]
pub(super) enum Paint {
    Tint,
    Palette {
        table: Arc<PaletteColorLut>,
        profile: Colour,
    },
    Refused,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    channel: usize,
    colour: [u8; 3],
    gain: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanRequest {
    pub(super) camera: Camera,
    pub(super) revision: u64,
    pub(super) channels: Vec<Selection>,
}

#[derive(Serialize)]
pub(super) struct CompositePlan {
    pub(super) revision: u64,
    pub(super) level: usize,
    groups: Vec<Group>,
    pub(super) profiles: Vec<Profile>,
}

#[derive(Serialize)]
pub(super) struct Profile {
    pub(super) sop: String,
    pub(super) channel: usize,
    pub(super) uri: String,
}

#[derive(Serialize)]
pub(super) struct Group {
    pub(super) frames: Vec<Input>,
    origin: [f64; 2],
    extent: [f64; 2],
    clip: [u32; 2],
    pub(super) nominal: [u32; 2],
    // Includes absent paths and authored colour refusals.
    pub(super) wanted: usize,
}

#[derive(Clone, Serialize)]
pub(super) struct Input {
    pub(super) sop: String,
    pub(super) frame: u32,
    pub(super) channel: usize,
    #[serde(skip)]
    pub(super) samples: SlideSamples,
    #[serde(skip)]
    pub(super) tint: Tint,
    #[serde(skip)]
    pub(super) gain: f32,
}

impl Inventory {
    pub(super) fn discover(pyramid: &SlidePyramid) -> Option<Self> {
        let (anchor_level, first, first_tile) = pyramid.levels.iter().find_map(|level| {
            level
                .instances
                .iter()
                .filter(|sop| eligible_samples(sop))
                .find_map(|sop| {
                    sop.composite_reference_tile()
                        .map(|tile| (level, sop, tile))
                })
        })?;
        let focus = first.focus_um(first_tile, anchor_level.origin[2]);
        let computed_focus = matches!(
            first_tile.focal_plane,
            ocelli_dicom::SlideFocalPlane::Ordinal(_)
        );
        // The first verified acquisition of each local identifier is the
        // evidence reference for other SOPs. Unused declarations never
        // become controls or displace a verified acquisition.
        let mut anchors = BTreeMap::new();
        for level in &pyramid.levels {
            for sop in level.instances.iter().filter(|sop| eligible_samples(sop)) {
                for path in sop.optical_paths() {
                    if sop
                        .composite_focus(path, focus, level.origin[2], computed_focus)
                        .is_some()
                    {
                        anchors.entry(path.as_str()).or_insert(sop);
                    }
                }
                if anchors.len() > MAX_CHANNELS {
                    return None;
                }
            }
        }
        let anchors: Vec<_> = anchors.into_iter().collect();
        if anchors.len() < 2 {
            return None;
        }
        let mut level_focus = Vec::new();
        let mut eligible: Vec<BTreeSet<_>> = Vec::new();
        for level in &pyramid.levels {
            let matches = || {
                level
                    .instances
                    .iter()
                    .filter(|sop| eligible_samples(sop))
                    .flat_map(|sop| {
                        anchors
                            .iter()
                            .enumerate()
                            .filter_map(move |(channel, (path, anchor))| {
                                sop.same_optical_path(anchor, path)
                                    .then_some((sop, channel, *path))
                            })
                    })
            };
            // A computed dense coordinate can have rounding error. Select
            // one explicit Z for the whole resolution and keep every sparse
            // channel on that exact plane, independent of enabled channels.
            let canonical = if computed_focus {
                matches()
                    .filter(|(sop, _, _)| sop.has_explicit_focus())
                    .filter_map(|(sop, _, path)| {
                        sop.composite_focus(path, focus, level.origin[2], true)
                    })
                    .min_by(|a, b| {
                        (a - focus)
                            .abs()
                            .total_cmp(&(b - focus).abs())
                            .then_with(|| a.total_cmp(b))
                    })
                    .unwrap_or(focus)
            } else {
                focus
            };
            level_focus.push(canonical);
            let mut grids = BTreeMap::<_, BTreeMap<_, Vec<_>>>::new();
            for (sop, channel, path) in matches() {
                if sop
                    .composite_focus(path, canonical, level.origin[2], false)
                    .is_some()
                {
                    grids
                        .entry((sop.tile_size(), sop.tile_grid_anchor()))
                        .or_default()
                        .entry(channel)
                        .or_default()
                        .push(sop.instance_uid().to_owned());
                }
            }
            // Prefer the lattice with the most distinct acquired paths.
            // A stable geometry ordering breaks ties independently of SOP order.
            let paths = grids
                .into_iter()
                .max_by(|(a_grid, a), (b_grid, b)| {
                    a.len().cmp(&b.len()).then_with(|| b_grid.cmp(a_grid))
                })
                .map_or_else(BTreeMap::new, |(_, paths)| paths);
            eligible.push(
                paths
                    .into_iter()
                    .flat_map(|(channel, sops)| sops.into_iter().map(move |sop| (sop, channel)))
                    .collect(),
            );
        }
        // A source needs multiple acquired paths on at least one shared
        // level. Remove paths that could not share any level's verified grid.
        if !eligible.iter().any(|pairs| {
            let mut ids = pairs.iter().map(|(_, index)| index);
            ids.next()
                .is_some_and(|first| ids.any(|other| other != first))
        }) {
            return None;
        }
        let acquired: BTreeSet<_> = eligible
            .iter()
            .flat_map(|pairs| pairs.iter().map(|(_, index)| *index))
            .collect();
        let channels: Vec<_> = anchors
            .iter()
            .enumerate()
            .filter(|(index, _)| acquired.contains(index))
            .zip(COLOURS.into_iter().cycle())
            .map(|((_, (path, _)), colour)| Channel {
                name: (*path).to_owned(),
                colour,
                authored: false,
            })
            .collect();
        let remap: BTreeMap<_, _> = acquired
            .into_iter()
            .enumerate()
            .map(|(new, old)| (old, new))
            .collect();
        for pairs in &mut eligible {
            *pairs = std::mem::take(pairs)
                .into_iter()
                .filter_map(|(sop, index)| remap.get(&index).map(|new| (sop, *new)))
                .collect();
        }
        let limited = pyramid.levels.iter().zip(&eligible).any(|(level, pairs)| {
            level.instances.iter().any(|sop| {
                sop.optical_paths().iter().any(|path| {
                    !channels
                        .iter()
                        .position(|channel: &Channel| channel.name == *path)
                        .is_some_and(|index| {
                            pairs.contains(&(sop.instance_uid().to_owned(), index))
                        })
                })
            })
        });
        Some(Self {
            channels,
            eligible,
            sources: BTreeMap::new(),
            level_focus,
            limited,
            active: None,
        })
    }

    pub(super) const fn limited(&self) -> bool {
        self.limited
    }

    pub(super) fn channels(&self) -> &[Channel] {
        &self.channels
    }

    pub(super) fn take_source(
        &mut self,
        level: usize,
        sop: &str,
        mut profiles: BTreeMap<String, MetadataElement>,
        mut palettes: BTreeMap<String, MetadataElement>,
        metadata_url: &str,
        resident: &mut usize,
    ) {
        let Some(eligible) = self.eligible.get(level) else {
            return;
        };
        let mut paints = BTreeMap::new();
        for (index, channel) in self.channels.iter_mut().enumerate() {
            if !eligible.contains(&(sop.to_owned(), index)) {
                continue;
            }
            let profile = profiles.remove(&channel.name);
            let palette = palettes.remove(&channel.name);
            let paint = match (palette, profile) {
                (None, None) => Paint::Tint,
                (Some(palette), Some(profile)) => {
                    channel.authored = true;
                    let record =
                        ocelli_dicom::slide_optical_palette(&palette)
                            .ok()
                            .and_then(|table| {
                                let bytes = table.heap_bytes() + size_of::<PaletteColorLut>();
                                if bytes > PROFILE_BUDGET - *resident {
                                    return None;
                                }
                                let mut next = *resident + bytes;
                                // Palette entries are RGB device values for the ICC.
                                let colour = declare_colour(
                                    Some(&profile),
                                    Some(SlideSamples::Rgb8),
                                    metadata_url,
                                    &mut next,
                                );
                                if matches!(
                                    colour,
                                    Colour::Refused | Colour::Missing | Colour::Grey
                                ) {
                                    return None;
                                }
                                *resident = next;
                                Some(Paint::Palette {
                                    table: Arc::new(table),
                                    profile: colour,
                                })
                            });
                    record.unwrap_or(Paint::Refused)
                }
                _ => {
                    channel.authored = true;
                    Paint::Refused
                }
            };
            paints.insert(channel.name.clone(), paint);
        }
        self.sources.insert(sop.to_owned(), paints);
    }

    pub(super) fn settle_declarations(&mut self) {
        for paints in self.sources.values_mut() {
            for channel in &self.channels {
                if channel.authored
                    && let Some(paint @ Paint::Tint) = paints.get_mut(&channel.name)
                {
                    *paint = Paint::Refused;
                }
            }
        }
    }

    pub(super) fn paint(&self, sop: &str, channel: usize) -> Option<&Paint> {
        self.sources
            .get(sop)?
            .get(&self.channels.get(channel)?.name)
    }

    pub(super) fn paint_mut(&mut self, sop: &str, channel: usize) -> Option<&mut Paint> {
        self.sources
            .get_mut(sop)?
            .get_mut(&self.channels.get(channel)?.name)
    }

    pub(super) fn selection(
        &self,
        revision: u64,
        mut settings: Vec<Selection>,
    ) -> Result<Vec<Selection>, Error> {
        if revision == 0
            || self
                .active
                .as_ref()
                .is_some_and(|plan| revision <= plan.revision)
            || settings.len() > MAX_SELECTED
            || settings.iter().any(|item| {
                self.channels.get(item.channel).is_none() || !(0.0..=4.0).contains(&item.gain)
            })
        {
            return Err(Error::Scope);
        }
        settings.sort_unstable_by_key(|item| item.channel);
        if settings
            .array_windows::<2>()
            .any(|[a, b]| a.channel == b.channel)
        {
            return Err(Error::Scope);
        }
        Ok(settings)
    }

    pub(super) fn supports(&self, index: usize, settings: &[Selection]) -> bool {
        settings.is_empty()
            || self.eligible.get(index).is_some_and(|paths| {
                paths
                    .iter()
                    .any(|(_, channel)| settings.iter().any(|item| item.channel == *channel))
            })
    }

    pub(super) fn plan(
        &self,
        revision: u64,
        index: usize,
        level: &SlideLevel,
        offset: [f64; 2],
        camera: &Camera,
        settings: &[Selection],
    ) -> Result<CompositePlan, Error> {
        let bounds = window_bounds(level, offset, camera);
        let mut groups: BTreeMap<[u32; 2], Group> = BTreeMap::new();
        let mut profiles = BTreeMap::new();
        let mut remaining = VISIBLE_MAX;
        for setting in settings {
            let name = &self.channels.get(setting.channel).ok_or(Error::Scope)?.name;
            let tint = Tint::new(setting.colour);
            for sop in &level.instances {
                let Some(paint) = self.paint(sop.instance_uid(), setting.channel) else {
                    continue;
                };
                let focus = *self.level_focus.get(index).ok_or(Error::Scope)?;
                let frames = sop
                    .composite_frames(bounds, name, focus, level.origin[2], remaining)
                    .map_err(|_| Error::Budget)?;
                remaining -= frames.len();
                if !frames.is_empty()
                    && let Paint::Palette {
                        profile: Colour::Pending(uri),
                        ..
                    } = paint
                {
                    let uid = sop.instance_uid().to_owned();
                    profiles
                        .entry((uid.clone(), setting.channel))
                        .or_insert_with(|| Profile {
                            sop: uid,
                            channel: setting.channel,
                            uri: uri.clone(),
                        });
                }
                for frame in frames {
                    let tile = sop.tile(frame).ok_or(Error::Scope)?;
                    let group = groups.entry(tile.origin).or_insert_with(|| {
                        let [x, y] = tile.origin;
                        let [sx, sy] = level.downsample;
                        Group {
                            frames: Vec::new(),
                            origin: [offset[0] + f64::from(x) * sx, offset[1] + f64::from(y) * sy],
                            extent: [f64::from(tile.size[0]) * sx, f64::from(tile.size[1]) * sy],
                            clip: tile.size,
                            nominal: sop.tile_size(),
                            wanted: settings.len(),
                        }
                    });
                    if group
                        .frames
                        .last()
                        .is_some_and(|item| item.channel == setting.channel)
                    {
                        return Err(Error::Scope);
                    }
                    group.frames.push(Input {
                        sop: sop.instance_uid().to_owned(),
                        frame,
                        channel: setting.channel,
                        samples: sop.native_samples().ok_or(Error::Scope)?,
                        tint,
                        gain: setting.gain,
                    });
                }
            }
        }
        Ok(CompositePlan {
            revision,
            level: index,
            groups: groups.into_values().collect(),
            profiles: profiles.into_values().collect(),
        })
    }

    pub(super) fn group(&self, revision: u64, index: usize) -> Option<&Group> {
        let plan = self
            .active
            .as_ref()
            .filter(|plan| plan.revision == revision)?;
        plan.groups.get(index)
    }
}

fn eligible_samples(sop: &SlideInstance) -> bool {
    sop.identity_monochrome()
        && sop
            .tile_size()
            .into_iter()
            .all(|axis| axis <= super::TILE_MAX)
}

pub(super) fn multiple_mono_paths(pyramid: &SlidePyramid) -> bool {
    pyramid
        .levels
        .iter()
        .flat_map(|level| &level.instances)
        .filter(|sop| sop.native_samples().is_some_and(mono))
        .flat_map(SlideInstance::optical_paths)
        .collect::<BTreeSet<_>>()
        .len()
        > 1
}

pub(super) const fn mono(samples: SlideSamples) -> bool {
    matches!(samples, SlideSamples::Grey8 | SlideSamples::Grey16)
}

#[derive(Clone, Copy)]
pub(super) struct Tint([f32; 3]);

impl Tint {
    pub(super) fn new(colour: [u8; 3]) -> Self {
        Self(colour.map(|byte| {
            let encoded = f32::from(byte) / 255.0;
            if encoded <= 0.04045 {
                encoded / 12.92
            } else {
                ((encoded + 0.055) / 1.055).powf(2.4)
            }
        }))
    }
}

enum ColourMap<'a> {
    Tint(Tint),
    Palette(&'a PaletteColorLut, &'a IccTransform),
}

pub(super) struct Plane<'a> {
    raw: &'a [u8],
    samples: SlideSamples,
    colour: ColourMap<'a>,
    gain: f32,
}

impl<'a> Plane<'a> {
    pub(super) fn tinted(raw: &'a [u8], samples: SlideSamples, tint: Tint, gain: f32) -> Self {
        Self {
            raw,
            samples,
            colour: ColourMap::Tint(tint),
            gain,
        }
    }

    pub(super) fn from_frame(raw: &'a [u8], item: &Input, paint: &'a Paint) -> Option<Self> {
        match paint {
            Paint::Tint => Some(Self::tinted(raw, item.samples, item.tint, item.gain)),
            Paint::Palette {
                table,
                profile: Colour::Applied(icc),
            } => Some(Self {
                raw,
                samples: item.samples,
                colour: ColourMap::Palette(table, icc),
                gain: item.gain,
            }),
            Paint::Palette { .. } | Paint::Refused => None,
        }
    }

    fn at(&self, index: usize) -> [f32; 3] {
        let (stored, maximum) = match self.samples {
            SlideSamples::Grey8 => (self.raw.get(index).copied().map_or(0, u16::from), 255.0),
            SlideSamples::Grey16 => (
                self.raw
                    .as_chunks::<2>()
                    .0
                    .get(index)
                    .copied()
                    .map_or(0, u16::from_le_bytes),
                65_535.0,
            ),
            SlideSamples::Rgb8 => return [0.0; 3],
        };
        match self.colour {
            ColourMap::Tint(Tint(rgb)) => {
                let intensity = f32::from(stored) / maximum * self.gain;
                rgb.map(|component| component * intensity)
            }
            ColourMap::Palette(table, profile) => table
                .profiled_linear(Stored(f32::from(stored)), profile)
                .map(|component| component * self.gain),
        }
    }
}

pub(super) fn composite(planes: &[Plane<'_>], pixels: &mut [u8]) {
    for (index, rgb) in pixels.as_chunks_mut::<3>().0.iter_mut().enumerate() {
        let mut sum = [0.0_f32; 3];
        for plane in planes {
            for (to, from) in sum.iter_mut().zip(plane.at(index)) {
                *to += from;
            }
        }
        *rgb = sum.map(|component| {
            let encoded = encode_srgb(component.clamp(0.0, 1.0)) * 255.0;
            let code = ocelli_core::exact_f32_integer(encoded.round_ties_even())
                .map_or(0, |value| value.magnitude);
            u8::try_from(code).unwrap_or(255)
        });
    }
}

impl Paint {
    pub(super) fn usable(&self) -> bool {
        matches!(
            self,
            Self::Tint
                | Self::Palette {
                    profile: Colour::Applied(_),
                    ..
                }
        )
    }
}

pub(crate) struct Work {
    pub(super) count: usize,
    pub(super) wanted: usize,
    pub(super) sources: Vec<(Arc<[u8]>, Input, Paint)>,
}

impl Work {
    pub(crate) fn draw(self) -> Result<Vec<u8>, Error> {
        let missing = u8::try_from(self.wanted - self.sources.len()).map_err(|_| Error::Scope)?;
        let mut reply = Vec::new();
        if self.sources.is_empty() {
            reply.push(missing);
            return Ok(reply);
        }
        let total = self.count * 3 + 1;
        reply.try_reserve_exact(total).map_err(|_| Error::Budget)?;
        reply.push(missing);
        reply.resize(total, 0);
        let planes: Vec<_> = self
            .sources
            .iter()
            .filter_map(|(raw, item, paint)| Plane::from_frame(raw, item, paint))
            .collect();
        composite(&planes, reply.get_mut(1..).ok_or(Error::Scope)?);
        Ok(reply)
    }
}
