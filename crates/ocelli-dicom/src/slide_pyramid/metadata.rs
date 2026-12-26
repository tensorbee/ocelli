//! DICOM attributes and functional-group admission for slide discovery.

use std::collections::BTreeMap;

use super::{
    Candidate, Concatenation, Error, FrameLocations, FullLayout, Geometry, SlideIdentity,
    SlideInstance, SlideSamples, SparsePosition,
};
use crate::{
    MetadataElement, MetadataSet, MetadataValue, Tag, VR,
    dicomweb::validated_instance_uid_text,
    frame_geometry::{parse_decimal_components, positions_coincide},
    parse::overlay::{
        ByteOrder, DataSet as NativeSet, Element as NativeElement, Envelope, IndexError,
        Items as NativeItems,
    },
};

const STORAGE: &str = "1.2.840.10008.5.1.4.1.1.77.1.6";
const MAX_PATHS: usize = 256;
const INDEX_BYTES: usize = 64 * 1024 * 1024;

const IMAGE_TYPE: Tag = Tag(0x0008, 0x0008);
const CLASS: Tag = Tag(0x0008, 0x0016);
const INSTANCE: Tag = Tag(0x0008, 0x0018);
const FOCAL_STEP: Tag = Tag(0x0018, 0x0088);
const PYRAMID: Tag = Tag(0x0008, 0x0019);
const STUDY: Tag = Tag(0x0020, 0x000d);
const SERIES: Tag = Tag(0x0020, 0x000e);
const REFERENCE: Tag = Tag(0x0020, 0x0052);
const CONCAT_SOURCE: Tag = Tag(0x0020, 0x0242);
const CONCAT_UID: Tag = Tag(0x0020, 0x9161);
const CONCAT_NUMBER: Tag = Tag(0x0020, 0x9162);
const CONCAT_TOTAL: Tag = Tag(0x0020, 0x9163);
const CONCAT_OFFSET: Tag = Tag(0x0020, 0x9228);
const ORGANIZATION: Tag = Tag(0x0020, 0x9311);
const FRAMES: Tag = Tag(0x0028, 0x0008);
const ROWS: Tag = Tag(0x0028, 0x0010);
const COLUMNS: Tag = Tag(0x0028, 0x0011);
const SPACING: Tag = Tag(0x0028, 0x0030);
const PIXEL_MEASURES: Tag = Tag(0x0028, 0x9110);
const X: Tag = Tag(0x0040, 0x072a);
const Y: Tag = Tag(0x0040, 0x073a);
const Z: Tag = Tag(0x0040, 0x074a);
const MATRIX_COLUMNS: Tag = Tag(0x0048, 0x0006);
const MATRIX_ROWS: Tag = Tag(0x0048, 0x0007);
const MATRIX_ORIGIN: Tag = Tag(0x0048, 0x0008);
const ORIENTATION: Tag = Tag(0x0048, 0x0102);
const OPTICAL_PATHS: Tag = Tag(0x0048, 0x0105);
const OPTICAL_PATH_ID: Tag = Tag(0x0048, 0x0106);
const OPTICAL_PATH_GROUP: Tag = Tag(0x0048, 0x0207);
const SLIDE_POSITION: Tag = Tag(0x0048, 0x021a);
const COLUMN_POSITION: Tag = Tag(0x0048, 0x021e);
const ROW_POSITION: Tag = Tag(0x0048, 0x021f);
const OPTICAL_PATH_COUNT: Tag = Tag(0x0048, 0x0302);
const FOCAL_PLANE_COUNT: Tag = Tag(0x0048, 0x0303);
const SHARED: Tag = Tag(0x5200, 0x9229);
const PER_FRAME: Tag = Tag(0x5200, 0x9230);

pub(super) fn read_candidate(
    bytes: &[u8],
    sparse_remaining: &mut usize,
) -> Result<Option<Candidate>, Error> {
    let envelope = Envelope::read(bytes)?;
    if envelope.sop_class_uid() != STORAGE {
        return Ok(None);
    }
    let part10 = envelope
        .index_source(INDEX_BYTES)
        .map_err(|error| match error {
            IndexError::Part10(error) => Error::Part10(error),
            IndexError::Budget => Error::Budget,
            IndexError::Allocation => Error::Allocation,
        })?;
    let dataset = DataSet::Native(part10.data_set(), part10.byte_order());
    if uid(dataset, CLASS)? != envelope.sop_class_uid()
        || uid(dataset, INSTANCE)? != envelope.sop_instance_uid()
    {
        return Err(Error::Identity);
    }
    candidate(
        dataset,
        part10.envelope().transfer_syntax().uid(),
        None,
        sparse_remaining,
    )
}

pub(super) fn read_json(
    data: &MetadataSet,
    sparse_remaining: &mut usize,
) -> Result<Option<Candidate>, Error> {
    let dataset = DataSet::Json(data);
    let pixel_data = Tag(0x7fe0, 0x0010);
    if data.get(pixel_data).is_some_and(|element| {
        !matches!(
            element.value(),
            MetadataValue::BulkDataUri(_) | MetadataValue::Empty
        )
    }) {
        return Err(Error::Attribute(pixel_data));
    }
    if uid(dataset, CLASS)? != STORAGE {
        return Ok(None);
    }
    candidate(
        dataset,
        super::SLIDE_NATIVE_SYNTAX,
        samples(dataset),
        sparse_remaining,
    )
}

fn candidate(
    dataset: DataSet<'_>,
    syntax: &'static str,
    samples: Option<SlideSamples>,
    sparse_remaining: &mut usize,
) -> Result<Option<Candidate>, Error> {
    match text_at(required(dataset, IMAGE_TYPE)?, VR::CS, IMAGE_TYPE, 2)?.trim_matches(' ') {
        "VOLUME" => Ok(Some(read_instance(
            dataset,
            syntax,
            samples,
            sparse_remaining,
        )?)),
        "THUMBNAIL" | "LABEL" | "OVERVIEW" | "LOCALIZER" => Ok(None),
        _ => Err(Error::Attribute(IMAGE_TYPE)),
    }
}

fn samples(data: DataSet<'_>) -> Option<SlideSamples> {
    let sample_count = short(data, Tag(0x0028, 0x0002)).ok()?;
    let photo = Tag(0x0028, 0x0004);
    let photo = text(required(data, photo).ok()?, VR::CS, photo)
        .ok()?
        .trim_matches(' ');
    let bits = short(data, Tag(0x0028, 0x0100)).ok()?;
    if !matches!(bits, 8 | 16) {
        return None;
    }
    for (tag, expected) in [(0x0101, bits), (0x0102, bits - 1), (0x0103, 0)] {
        if short(data, Tag(0x0028, tag)).ok()? != expected {
            return None;
        }
    }
    match (sample_count, photo, bits) {
        (1, "MONOCHROME2", 8) => Some(SlideSamples::Grey8),
        (1, "MONOCHROME2", 16) => Some(SlideSamples::Grey16),
        (3, "RGB", 8) if short(data, Tag(0x0028, 0x0006)).ok()? == 0 => Some(SlideSamples::Rgb8),
        _ => None,
    }
}

// PS3.3 C.8.12.4 defines identity Rescale and Presentation LUT for
// MONOCHROME2. Legacy metadata can omit identity defaults. A declared
// alternative must not enter the composite as direct intensity samples.
fn identity_monochrome(data: DataSet<'_>, samples: Option<SlideSamples>) -> bool {
    if !matches!(samples, Some(SlideSamples::Grey8 | SlideSamples::Grey16)) {
        return false;
    }
    let equals = |tag, expected: f64| match optional(data, tag) {
        Ok(None) => true,
        Ok(Some(value)) => {
            decimals::<1>(value, tag).is_ok_and(|[value]| (value - expected).abs() == 0.0)
        }
        Err(_) => false,
    };
    let shape = Tag(0x2050, 0x0020);
    let identity = match optional(data, shape) {
        Ok(None) => true,
        Ok(Some(value)) => text(value, VR::CS, shape).is_ok_and(|shape| shape.trim() == "IDENTITY"),
        Err(_) => false,
    };
    identity && equals(Tag(0x0028, 0x1052), 0.0) && equals(Tag(0x0028, 0x1053), 1.0)
}

fn read_instance(
    data: DataSet<'_>,
    syntax: &'static str,
    samples: Option<SlideSamples>,
    sparse_remaining: &mut usize,
) -> Result<Candidate, Error> {
    let count = text(required(data, FRAMES)?, VR::IS, FRAMES)?
        .trim_matches(' ')
        .parse::<i32>()
        .ok()
        .and_then(|count| u32::try_from(count).ok())
        .filter(|count| *count > 0)
        .ok_or(Error::Attribute(FRAMES))?;
    let groups = FrameGroups::new(data, count)?;
    let measures = groups
        .macro_for(None, PIXEL_MEASURES)?
        .ok_or(Error::Attribute(PIXEL_MEASURES))?;
    let geometry = geometry(data, pixel_spacing(measures)?)?;
    let full = match optional(data, ORGANIZATION)?
        .map(|element| text(element, VR::CS, ORGANIZATION))
        .transpose()?
        .map(str::trim)
    {
        Some("TILED_FULL") => true,
        Some("TILED_SPARSE") | None => false,
        _ => return Err(Error::Attribute(ORGANIZATION)),
    };
    let tile_size = [
        positive(u32::from(short(data, COLUMNS)?), COLUMNS)?,
        positive(u32::from(short(data, ROWS)?), ROWS)?,
    ];
    let paths = optical_paths(data, full)?;
    let optics = optical_evidence(data)?;
    let concatenation = read_concatenation(data)?;
    let matrix = geometry.size;
    let setup = FrameSetup {
        groups,
        geometry,
        size: tile_size,
        count,
        paths: &paths,
    };
    let frames = if full {
        setup.full(data, measures, concatenation.as_ref())?
    } else {
        setup.sparse(sparse_remaining)?
    };
    Ok(Candidate {
        identity: SlideIdentity {
            study_uid: uid(data, STUDY)?.to_owned(),
            series_uid: uid(data, SERIES)?.to_owned(),
            frame_of_reference_uid: uid(data, REFERENCE)?.to_owned(),
            pyramid_uid: optional(data, PYRAMID)?
                .map(|element| checked_uid(element, PYRAMID).map(str::to_owned))
                .transpose()?,
        },
        geometry,
        instance: SlideInstance {
            uid: uid(data, INSTANCE)?.to_owned(),
            concatenation_source_uid: concatenation.as_ref().map(|piece| piece.source_uid.clone()),
            syntax,
            samples,
            identity_monochrome: identity_monochrome(data, samples),
            count,
            matrix,
            tile_size,
            paths,
            optical_evidence: optics.evidence,
            optical_profiles: optics.profiles,
            optical_palettes: optics.palettes,
            frames,
        },
        concatenation,
    })
}

fn geometry(data: DataSet<'_>, spacing: [f64; 2]) -> Result<Geometry, Error> {
    let origin_item = item(required(data, MATRIX_ORIGIN)?, MATRIX_ORIGIN)?;
    let origin = [
        decimal(origin_item, X)?,
        decimal(origin_item, Y)?,
        optional(origin_item, Z)?
            .map(|value| decimals::<1>(value, Z).map(|[z]| z))
            .transpose()?
            .unwrap_or(0.0),
    ];
    let orientation = decimals::<6>(required(data, ORIENTATION)?, ORIENTATION)?;
    let [rx, ry, rz, cx, cy, cz] = orientation;
    let row = glam::DVec3::new(rx, ry, rz);
    let column = glam::DVec3::new(cx, cy, cz);
    let tolerance = ocelli_pixel::DIRECTION_COSINE_TOLERANCE;
    if (row.length() - 1.0).abs() > tolerance
        || (column.length() - 1.0).abs() > tolerance
        || row.dot(column).abs() > tolerance
    {
        return Err(Error::Attribute(ORIENTATION));
    }
    Ok(Geometry {
        size: [
            positive(word(data, MATRIX_COLUMNS)?, MATRIX_COLUMNS)?,
            positive(word(data, MATRIX_ROWS)?, MATRIX_ROWS)?,
        ],
        spacing,
        origin,
        orientation,
    })
}

fn optical_paths(data: DataSet<'_>, full: bool) -> Result<Vec<String>, Error> {
    let items = sequence(required(data, OPTICAL_PATHS)?, OPTICAL_PATHS)?;
    if items.len() == 0 || items.len() > MAX_PATHS {
        return Err(Error::Attribute(OPTICAL_PATHS));
    }
    let count = optional(data, OPTICAL_PATH_COUNT)?
        .map(|element| read_word(element, OPTICAL_PATH_COUNT))
        .transpose()?;
    if (full && count.is_none()) || count.is_some_and(|count| count as usize != items.len()) {
        return Err(Error::Attribute(OPTICAL_PATH_COUNT));
    }
    let mut paths = Vec::new();
    paths
        .try_reserve_exact(items.len())
        .map_err(|_| Error::Allocation)?;
    for path in items {
        let id = path_identifier(path)?;
        if paths.iter().any(|known| known == id) {
            return Err(Error::Attribute(OPTICAL_PATH_ID));
        }
        paths.push(id.to_owned());
    }
    Ok(paths)
}

// Objective magnification can change by resolution. This projection pairs
// the acquired illumination, filter stack and channels, leaving colour
// calibration and lens characteristics to later stages.
#[derive(Default)]
struct Optics {
    evidence: BTreeMap<String, Vec<(Tag, MetadataElement)>>,
    profiles: BTreeMap<String, MetadataElement>,
    palettes: BTreeMap<String, MetadataElement>,
}

fn optical_evidence(data: DataSet<'_>) -> Result<Optics, Error> {
    const TYPE: Tag = Tag(0x0022, 0x0016);
    const WAVELENGTH: Tag = Tag(0x0022, 0x0055);
    const COLOUR: Tag = Tag(0x0048, 0x0108);
    const CHANNEL_TAGS: [Tag; 12] = [
        TYPE,
        WAVELENGTH,
        COLOUR,
        Tag(0x0048, 0x0100),
        Tag(0x0048, 0x0107),
        Tag(0x0022, 0x0017),
        Tag(0x0022, 0x0018),
        Tag(0x0022, 0x001a),
        Tag(0x0022, 0x0001),
        Tag(0x0022, 0x0002),
        Tag(0x0022, 0x0003),
        Tag(0x0022, 0x0004),
    ];
    let mut optics = Optics::default();
    if let DataSet::Json(data) = data {
        let paths = sequence(required(DataSet::Json(data), OPTICAL_PATHS)?, OPTICAL_PATHS)?;
        for path in paths {
            let DataSet::Json(item) = path else { continue };
            let identifier = path_identifier(path)?;
            if let Some(profile) = item.get(Tag(0x0028, 0x2000)) {
                optics
                    .profiles
                    .insert(identifier.to_owned(), profile.clone());
            }
            if let Some(palette) = item.get(Tag(0x0048, 0x0120)) {
                optics
                    .palettes
                    .insert(identifier.to_owned(), palette.clone());
            }
            let sequence_present = |tag, maximum| {
                item.get(tag).is_some_and(|value| {
                    matches!(value.value(),
                    MetadataValue::Sequence(items) if !items.is_empty()
                        && items.len() <= maximum && items.iter().all(coded_identity))
                })
            };
            let has_wavelength = item.get(WAVELENGTH).is_some_and(|value| {
                matches!(value.value(), MetadataValue::Float32(values) if matches!(values.as_slice(), [wavelength] if wavelength.is_finite() && *wavelength > 0.0))
            });
            if sequence_present(TYPE, usize::MAX) && (has_wavelength || sequence_present(COLOUR, 1))
            {
                let declaration = CHANNEL_TAGS
                    .into_iter()
                    .filter_map(|tag| item.get(tag).map(|value| (tag, value.clone())))
                    .collect();
                optics.evidence.insert(identifier.to_owned(), declaration);
            }
        }
    }
    Ok(optics)
}

fn coded_identity(code: &MetadataSet) -> bool {
    let present = |tag, vr| {
        text(required(DataSet::Json(code), tag).ok()?, vr, tag)
            .ok()
            .filter(|value| !value.trim().is_empty())
    };
    let scheme = present(Tag(0x0008, 0x0102), VR::SH).is_some();
    let short = present(Tag(0x0008, 0x0100), VR::SH).is_some();
    let long = present(Tag(0x0008, 0x0119), VR::UC).is_some();
    let urn = present(Tag(0x0008, 0x0120), VR::UR).is_some();
    matches!((short, long, urn), (false, false, true))
        || (scheme
            && matches!(
                (short, long, urn),
                (true, false, false) | (false, true, false)
            ))
}

fn read_concatenation(data: DataSet<'_>) -> Result<Option<Concatenation>, Error> {
    let Some(value) = optional(data, CONCAT_UID)? else {
        if [CONCAT_SOURCE, CONCAT_OFFSET, CONCAT_NUMBER, CONCAT_TOTAL]
            .into_iter()
            .any(|tag| data.get(tag).is_some())
        {
            return Err(Error::Attribute(CONCAT_UID));
        }
        return Ok(None);
    };
    let number = short(data, CONCAT_NUMBER)?;
    let offset = word(data, CONCAT_OFFSET)?;
    let total = optional(data, CONCAT_TOTAL)?
        .map(|value| read_short(value, CONCAT_TOTAL))
        .transpose()?;
    if number == 0
        || (number == 1) != (offset == 0)
        || total.is_some_and(|total| total < 2 || total < number)
    {
        return Err(Error::TileAddresses);
    }
    Ok(Some(Concatenation {
        uid: checked_uid(value, CONCAT_UID)?.to_owned(),
        source_uid: uid(data, CONCAT_SOURCE)?.to_owned(),
        number,
        total,
        offset,
    }))
}

struct FrameGroups<'a> {
    shared: Option<DataSet<'a>>,
    per_frame: Option<Items<'a>>,
}

impl<'a> FrameGroups<'a> {
    fn new(data: DataSet<'a>, count: u32) -> Result<Self, Error> {
        let shared = optional(data, SHARED)?
            .map(|element| sequence(element, SHARED))
            .transpose()?;
        if shared.as_ref().is_some_and(|items| items.len() > 1) {
            return Err(Error::Attribute(SHARED));
        }
        let per_frame = optional(data, PER_FRAME)?
            .map(|element| sequence(element, PER_FRAME))
            .transpose()?;
        if per_frame
            .as_ref()
            .is_some_and(|items| items.len() != count as usize)
        {
            return Err(Error::Attribute(PER_FRAME));
        }
        Ok(Self {
            shared: shared.and_then(|mut items| items.next()),
            per_frame,
        })
    }

    fn macro_for(
        &self,
        frame: Option<DataSet<'a>>,
        tag: Tag,
    ) -> Result<Option<DataSet<'a>>, Error> {
        let from = |place: Option<DataSet<'a>>| {
            place
                .map(|place| optional(place, tag))
                .transpose()
                .map(Option::flatten)
        };
        let local = from(frame)?;
        let shared = from(self.shared)?;
        if local.is_some() && shared.is_some() {
            return Err(Error::Attribute(tag));
        }
        local.or(shared).map(|group| item(group, tag)).transpose()
    }
}

struct FrameSetup<'a, 'p> {
    groups: FrameGroups<'a>,
    geometry: Geometry,
    size: [u32; 2],
    count: u32,
    paths: &'p [String],
}

impl<'a> FrameSetup<'a, '_> {
    fn check_measures_placement(frame: Option<DataSet<'a>>) -> Result<(), Error> {
        if frame.is_some_and(|frame| frame.get(PIXEL_MEASURES).is_some()) {
            return Err(Error::Attribute(PIXEL_MEASURES));
        }
        Ok(())
    }

    fn full(
        self,
        data: DataSet<'_>,
        measures: DataSet<'_>,
        concatenation: Option<&Concatenation>,
    ) -> Result<FrameLocations, Error> {
        let focal = positive(word(data, FOCAL_PLANE_COUNT)?, FOCAL_PLANE_COUNT)?;
        let focal_step = optional(measures, FOCAL_STEP)?
            .map(|value| decimals::<1>(value, FOCAL_STEP).map(|[mm]| mm))
            .transpose()?;
        let focal_step_mm = if focal > 1 {
            focal_step
                .filter(|step| *step > 0.0)
                .ok_or(Error::Attribute(FOCAL_STEP))?
        } else {
            0.0
        };
        if focal_step.is_some_and(|step| step < 0.0)
            || !(f64::from(focal - 1) * focal_step_mm).is_finite()
        {
            return Err(Error::Attribute(FOCAL_STEP));
        }
        let layout = FullLayout::new(
            self.geometry.size,
            self.size,
            focal,
            focal_step_mm,
            self.paths.len(),
            concatenation.map_or(0, |c| c.offset),
        )?;
        let end = u64::from(layout.offset) + u64::from(self.count);
        if end > layout.total_frames || (concatenation.is_none() && end != layout.total_frames) {
            return Err(Error::TileAddresses);
        }
        if let Some(frames) = self.groups.per_frame.clone() {
            for (index, frame) in (0..self.count).zip(frames) {
                self.check_full_frame(layout, index, Some(frame))?;
            }
        } else if self.groups.macro_for(None, SLIDE_POSITION)?.is_some()
            || self.groups.macro_for(None, OPTICAL_PATH_GROUP)?.is_some()
        {
            // A shared macro is constant. For the monotone full address
            // ordering compare the first and last values without expanding it.
            self.check_full_frame(layout, 0, None)?;
            let position = self.groups.macro_for(None, SLIDE_POSITION)?.is_some();
            if position && self.count > 1 && layout.tiles_per_path > 1 {
                return Err(Error::TileAddresses);
            }
            self.check_full_frame(layout, self.count - 1, None)?;
        }
        Ok(FrameLocations::Full(layout))
    }

    fn check_full_frame(
        &self,
        layout: FullLayout,
        index: u32,
        frame: Option<DataSet<'a>>,
    ) -> Result<(), Error> {
        Self::check_measures_placement(frame)?;
        let (origin, path, plane) = layout
            .address(index, self.size)
            .ok_or(Error::TileAddresses)?;
        if let Some(item) = self.groups.macro_for(frame, SLIDE_POSITION)? {
            let (explicit, measured) = position(item, self.geometry.size)?;
            if explicit != origin
                || !self.full_position_agrees(origin, plane, layout.focal_step_mm, measured)
            {
                return Err(Error::TileAddresses);
            }
        }
        if let Some(item) = self.groups.macro_for(frame, OPTICAL_PATH_GROUP)?
            && Some(path_identifier(item)?) != self.paths.get(path).map(String::as_str)
        {
            return Err(Error::TileAddresses);
        }
        Ok(())
    }

    fn full_position_agrees(
        &self,
        origin: [u32; 2],
        plane: u32,
        step: f64,
        measured: [f64; 3],
    ) -> bool {
        let [x, y, z] = self.matrix_position(origin);
        let expected = [x, y, z + f64::from(plane) * step];
        let [x, y, z_um] = measured;
        expected
            .into_iter()
            .zip([x, y, z_um / 1000.0])
            .all(|(value, measured)| positions_coincide(value, measured))
    }

    fn matrix_position(&self, [col, row]: [u32; 2]) -> [f64; 3] {
        // PS3.3 C.8.12.2 and C.8.12.14. Translate from the first pixel
        // centre along the slide's row and column direction cosines.
        let [rx, ry, rz, cx, cy, cz] = self.geometry.orientation;
        let [x, y, z_um] = self.geometry.origin;
        let column_mm = f64::from(col) * self.geometry.spacing[0];
        let row_mm = f64::from(row) * self.geometry.spacing[1];
        [
            x + rx * column_mm + cx * row_mm,
            y + ry * column_mm + cy * row_mm,
            z_um / 1000.0 + rz * column_mm + cz * row_mm,
        ]
    }

    fn sparse(self, remaining: &mut usize) -> Result<FrameLocations, Error> {
        *remaining = remaining
            .checked_sub(self.count as usize)
            .ok_or(Error::Budget)?;
        let mut positions = Vec::new();
        positions
            .try_reserve_exact(self.count as usize)
            .map_err(|_| Error::Allocation)?;
        if let Some(frames) = self.groups.per_frame.clone() {
            for frame in frames {
                positions.push(self.sparse_frame(Some(frame))?);
            }
        } else if self.count == 1 {
            positions.push(self.sparse_frame(None)?);
        } else {
            return Err(Error::Attribute(PER_FRAME));
        }
        let residue = |[column, row]: [u32; 2]| [column % self.size[0], row % self.size[1]];
        let start = residue(positions.first().ok_or(Error::TileAddresses)?.origin);
        if positions.iter().any(|pos| residue(pos.origin) != start) {
            return Err(Error::TileAddresses);
        }
        Ok(FrameLocations::Sparse {
            positions,
            anchor: start,
        })
    }

    fn sparse_frame(&self, frame: Option<DataSet<'a>>) -> Result<SparsePosition, Error> {
        Self::check_measures_placement(frame)?;
        let tile = self
            .groups
            .macro_for(frame, SLIDE_POSITION)?
            .ok_or(Error::Attribute(SLIDE_POSITION))?;
        let (origin, [x, y, z]) = position(tile, self.geometry.size)?;
        let [expected_x, expected_y, _] = self.matrix_position(origin);
        let xy_consistent = positions_coincide(expected_x, x) && positions_coincide(expected_y, y);
        let z = if z == 0.0 { 0.0 } else { z };
        let path = self
            .groups
            .macro_for(frame, OPTICAL_PATH_GROUP)?
            .ok_or(Error::Attribute(OPTICAL_PATH_GROUP))?;
        let id = path_identifier(path)?;
        let path = self
            .paths
            .iter()
            .position(|known| known == id)
            .ok_or(Error::Attribute(OPTICAL_PATH_ID))?;
        Ok(SparsePosition {
            origin,
            z,
            path: u16::try_from(path).map_err(|_| Error::Budget)?,
            xy_consistent,
        })
    }
}

fn position(data: DataSet<'_>, matrix: [u32; 2]) -> Result<([u32; 2], [f64; 3]), Error> {
    let coordinate = |tag, limit| {
        let element = required(data, tag)?;
        let signed = match element {
            Element::Native(element, order) => {
                let raw = order
                    .u32(native_value(element, VR::SL, tag)?)
                    .ok_or(Error::Attribute(tag))?;
                i32::from_ne_bytes(raw.to_ne_bytes())
            }
            Element::Json(value) => match value.value() {
                MetadataValue::Signed32(values) if value.vr() == VR::SL => only(values, tag)?,
                _ => return Err(Error::Attribute(tag)),
            },
        };
        u32::try_from(signed)
            .ok()
            .and_then(|value| value.checked_sub(1))
            .filter(|value| *value < limit)
            .ok_or(Error::Attribute(tag))
    };
    let origin = [
        coordinate(COLUMN_POSITION, matrix[0])?,
        coordinate(ROW_POSITION, matrix[1])?,
    ];
    Ok((
        origin,
        [decimal(data, X)?, decimal(data, Y)?, decimal(data, Z)?],
    ))
}

fn pixel_spacing(measures: DataSet<'_>) -> Result<[f64; 2], Error> {
    let [row, column] = decimals(required(measures, SPACING)?, SPACING)?;
    if row <= 0.0 || column <= 0.0 {
        return Err(Error::Attribute(SPACING));
    }
    Ok([column, row])
}

fn path_identifier(data: DataSet<'_>) -> Result<&str, Error> {
    let id = text(required(data, OPTICAL_PATH_ID)?, VR::SH, OPTICAL_PATH_ID)?.trim_matches(' ');
    if id.is_empty()
        || id.chars().count() > 16
        || id.contains('\\')
        || id.chars().any(char::is_control)
    {
        return Err(Error::Attribute(OPTICAL_PATH_ID));
    }
    Ok(id)
}

#[derive(Clone, Copy)]
enum DataSet<'a> {
    Native(NativeSet<'a>, ByteOrder),
    Json(&'a MetadataSet),
}

impl<'a> DataSet<'a> {
    fn get(self, tag: Tag) -> Option<Element<'a>> {
        match self {
            Self::Native(set, order) => set.get(tag).map(|element| Element::Native(element, order)),
            Self::Json(set) => set.get(tag).map(Element::Json),
        }
    }
}

#[derive(Clone, Copy)]
enum Element<'a> {
    Native(NativeElement<'a>, ByteOrder),
    Json(&'a MetadataElement),
}

#[derive(Clone)]
enum Items<'a> {
    Native(NativeItems<'a>, ByteOrder),
    Json(std::slice::Iter<'a, MetadataSet>),
}

impl<'a> Iterator for Items<'a> {
    type Item = DataSet<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Native(items, order) => items.next().map(|set| DataSet::Native(set, *order)),
            Self::Json(items) => items.next().map(DataSet::Json),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Native(items, _) => items.size_hint(),
            Self::Json(items) => items.size_hint(),
        }
    }
}

impl ExactSizeIterator for Items<'_> {}

fn optional(data: DataSet<'_>, tag: Tag) -> Result<Option<Element<'_>>, Error> {
    if let DataSet::Native(set, _) = data
        && set.get_unique(tag).is_none()
        && set.get(tag).is_some()
    {
        return Err(Error::Attribute(tag));
    }
    Ok(data.get(tag))
}

fn required(data: DataSet<'_>, tag: Tag) -> Result<Element<'_>, Error> {
    optional(data, tag)?.ok_or(Error::Attribute(tag))
}

fn sequence(element: Element<'_>, tag: Tag) -> Result<Items<'_>, Error> {
    match element {
        Element::Native(element, order) => element.items().map(|items| Items::Native(items, order)),
        Element::Json(element) => match element.value() {
            MetadataValue::Sequence(items) if element.vr() == VR::SQ => {
                Some(Items::Json(items.iter()))
            }
            _ => None,
        },
    }
    .ok_or(Error::Attribute(tag))
}

fn item(element: Element<'_>, tag: Tag) -> Result<DataSet<'_>, Error> {
    let mut items = sequence(element, tag)?;
    if items.len() != 1 {
        return Err(Error::Attribute(tag));
    }
    items.next().ok_or(Error::Attribute(tag))
}

fn native_value(element: NativeElement<'_>, vr: VR, tag: Tag) -> Result<&[u8], Error> {
    element
        .value()
        .filter(|_| element.vr() == vr)
        .ok_or(Error::Attribute(tag))
}

fn text(element: Element<'_>, vr: VR, tag: Tag) -> Result<&str, Error> {
    match element {
        Element::Native(element, _) => {
            std::str::from_utf8(native_value(element, vr, tag)?).map_err(|_| Error::Attribute(tag))
        }
        Element::Json(element) => match element.value() {
            MetadataValue::Text(values) if element.vr() == vr => match values.as_slice() {
                [value] => Ok(value),
                _ => Err(Error::Attribute(tag)),
            },
            _ => Err(Error::Attribute(tag)),
        },
    }
}

fn text_at(element: Element<'_>, vr: VR, tag: Tag, index: usize) -> Result<&str, Error> {
    match element {
        Element::Native(_, _) => text(element, vr, tag)?
            .split('\\')
            .nth(index)
            .ok_or(Error::Attribute(tag)),
        Element::Json(element) => match element.value() {
            MetadataValue::Text(values) if element.vr() == vr => values
                .get(index)
                .map(String::as_str)
                .ok_or(Error::Attribute(tag)),
            _ => Err(Error::Attribute(tag)),
        },
    }
}
fn uid(data: DataSet<'_>, tag: Tag) -> Result<&str, Error> {
    checked_uid(required(data, tag)?, tag)
}

fn checked_uid(element: Element<'_>, tag: Tag) -> Result<&str, Error> {
    validated_instance_uid_text(text(element, VR::UI, tag)?).map_err(|_| Error::Attribute(tag))
}

fn positive(value: u32, tag: Tag) -> Result<u32, Error> {
    (value > 0).then_some(value).ok_or(Error::Attribute(tag))
}

fn only<T: Copy>(values: &[T], tag: Tag) -> Result<T, Error> {
    match values {
        [value] => Ok(*value),
        _ => Err(Error::Attribute(tag)),
    }
}

fn word(data: DataSet<'_>, tag: Tag) -> Result<u32, Error> {
    read_word(required(data, tag)?, tag)
}

fn read_word(element: Element<'_>, tag: Tag) -> Result<u32, Error> {
    match element {
        Element::Native(element, order) => order
            .u32(native_value(element, VR::UL, tag)?)
            .ok_or(Error::Attribute(tag)),
        Element::Json(element) => match element.value() {
            MetadataValue::Unsigned32(values) if element.vr() == VR::UL => only(values, tag),
            _ => Err(Error::Attribute(tag)),
        },
    }
}

fn short(data: DataSet<'_>, tag: Tag) -> Result<u16, Error> {
    read_short(required(data, tag)?, tag)
}

fn read_short(element: Element<'_>, tag: Tag) -> Result<u16, Error> {
    match element {
        Element::Native(element, order) => order
            .u16(native_value(element, VR::US, tag)?)
            .ok_or(Error::Attribute(tag)),
        Element::Json(element) => match element.value() {
            MetadataValue::Unsigned16(values) if element.vr() == VR::US => only(values, tag),
            _ => Err(Error::Attribute(tag)),
        },
    }
}

fn decimals<const N: usize>(element: Element<'_>, tag: Tag) -> Result<[f64; N], Error> {
    let result = match element {
        Element::Native(_, _) => {
            parse_decimal_components(text(element, VR::DS, tag)?.split('\\'), tag)
        }
        Element::Json(element) => match element.value() {
            MetadataValue::Text(values) if element.vr() == VR::DS => {
                parse_decimal_components(values.iter().map(String::as_str), tag)
            }
            _ => return Err(Error::Attribute(tag)),
        },
    };
    result.map_err(|_| Error::Attribute(tag))
}

fn decimal(data: DataSet<'_>, tag: Tag) -> Result<f64, Error> {
    decimals(required(data, tag)?, tag).map(|[value]| value)
}
