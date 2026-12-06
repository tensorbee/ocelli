//! This crate provides JPEG bitstream reconstruction feature from JPEG XL images.

use std::borrow::Borrow;
use std::io::Write;

use brotli_decompressor::DecompressorWriter;
use jxl_bitstream::{Bitstream, U};
use jxl_frame::Frame;
use jxl_grid::{AllocHandle, AllocTracker};
use jxl_image::ImageHeader;
use jxl_oxide_common::Bundle;

use crate::huffman::HuffmanCode;

mod bit_writer;
mod bounded_brotli;
mod error;
mod huffman;
mod reconstruct;

pub use error::Error;
pub use reconstruct::JpegBitstreamReconstructor;

use error::Result;

/// Conservative header allocation owner. Charges are cumulative, so released
/// growth buffers and temporary component IDs remain counted. This exceeds
/// live storage and therefore also bounds every allocation overlap.
struct HeaderBudget {
    remaining: usize,
    exhausted: bool,
    shared: Option<AllocHandle>,
}

impl HeaderBudget {
    fn new(limit: usize) -> Self {
        Self {
            remaining: limit,
            exhausted: false,
            shared: None,
        }
    }

    fn allocation_error() -> jxl_bitstream::Error {
        jxl_bitstream::Error::ValidationFailed("reconstruction header allocation refused")
    }

    fn charge(&mut self, bytes: usize) -> Result<(), jxl_bitstream::Error> {
        let Some(remaining) = self.remaining.checked_sub(bytes) else {
            self.exhausted = true;
            return Err(Self::allocation_error());
        };
        if let Some(shared) = &mut self.shared {
            shared.extend(bytes).map_err(|_| {
                self.exhausted = true;
                Self::allocation_error()
            })?;
        }
        self.remaining = remaining;
        Ok(())
    }

    fn vector<T>(&mut self, count: usize) -> Result<Vec<T>, jxl_bitstream::Error> {
        let bytes = count.checked_mul(std::mem::size_of::<T>()).ok_or_else(|| {
            self.exhausted = true;
            Self::allocation_error()
        })?;
        self.charge(bytes)?;
        let mut values = Vec::new();
        values.try_reserve_exact(count).map_err(|_| {
            self.exhausted = true;
            Self::allocation_error()
        })?;
        Ok(values)
    }

    fn push<T>(&mut self, values: &mut Vec<T>, value: T) -> Result<(), jxl_bitstream::Error> {
        if values.len() == values.capacity() {
            let next = values
                .capacity()
                .checked_mul(2)
                .unwrap_or(usize::MAX)
                .max(4);
            let bytes = next.checked_mul(std::mem::size_of::<T>()).ok_or_else(|| {
                self.exhausted = true;
                Self::allocation_error()
            })?;
            self.charge(bytes)?;
            values.try_reserve_exact(next - values.len()).map_err(|_| {
                self.exhausted = true;
                Self::allocation_error()
            })?;
        }
        values.push(value);
        Ok(())
    }

    fn read_vec<T>(
        &mut self,
        bitstream: &mut Bitstream,
        count: usize,
        mut read: impl FnMut(&mut Bitstream, &mut Self) -> Result<T, jxl_bitstream::Error>,
    ) -> Result<Vec<T>, jxl_bitstream::Error> {
        let mut values = self.vector(count)?;
        for _ in 0..count {
            values.push(read(bitstream, self)?);
        }
        Ok(values)
    }

    fn copy_bytes(&mut self, bytes: &[u8]) -> Result<Vec<u8>, jxl_bitstream::Error> {
        let mut values = self.vector(bytes.len())?;
        values.extend_from_slice(bytes);
        Ok(values)
    }
}

const HEADER_ICC: &[u8] = b"ICC_PROFILE\0";
const HEADER_EXIF: &[u8] = b"Exif\0\0";
const HEADER_XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";

/// JPEG bitstream reconstruction data.
pub struct JpegBitstreamData {
    header: JpegBitstreamHeader,
    data: ReconstructionData,
    _workspace_charge: Option<AllocHandle>,
    _auxiliary_charge: Option<AllocHandle>,
}

enum ReconstructionData {
    Streaming(Box<DecompressorWriter<LimitedBytes>>),
    Complete {
        bytes: Vec<u8>,
        workspace_remaining: usize,
    },
}

impl ReconstructionData {
    fn bytes(&self) -> &[u8] {
        match self {
            Self::Streaming(stream) => &stream.get_ref().bytes,
            Self::Complete { bytes, .. } => bytes,
        }
    }
}

impl std::fmt::Debug for JpegBitstreamData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JpegBitstreamData")
            .field("header", &self.header)
            .finish_non_exhaustive()
    }
}

/// The legacy streaming entry retains its API. The bounded entry installs
/// the declared output length as a hard writer cap before Brotli sees data.
/// This caps output only. Brotli state and reconstruction working storage
/// require separate allocation owners before a caller can claim a total cap.
struct LimitedBytes {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for LimitedBytes {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        let length = self
            .bytes
            .len()
            .checked_add(data.len())
            .ok_or_else(|| std::io::Error::other("reconstruction output limit exceeded"))?;
        if length > self.limit {
            return Err(std::io::Error::other(
                "reconstruction output limit exceeded",
            ));
        }
        self.bytes
            .try_reserve_exact(data.len())
            .map_err(|_| std::io::Error::other("reconstruction output allocation refused"))?;
        self.bytes.extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl JpegBitstreamData {
    /// Decodes the JPEG bitstream reconstruction data from the buffer.
    ///
    /// Returns `Ok(Some(_))` if header is decoded successfully, and `Ok(None)` if the input is insufficient.
    ///
    /// # Errors
    /// This function returns an error if the header is invalid, or data section could not be decompressed.
    pub fn try_parse(data: &[u8]) -> Result<Option<Self>> {
        Self::try_parse_with_data_limit(data, usize::MAX)
    }

    /// Parses reconstruction data with a cumulative decompressed-data cap.
    ///
    /// Declared APP, COM, intermarker and tail lengths are checked together
    /// before creating the Brotli state. The writer also refuses a stream
    /// that produces more than its declaration before copying those bytes.
    /// This is not a cap on header, Brotli-state or coefficient allocations.
    ///
    /// # Errors
    /// Returns `LimitExceeded` for an excessive declaration, or the existing
    /// parse/decompression error for invalid input and excess actual output.
    pub fn try_parse_with_data_limit(data: &[u8], data_limit: usize) -> Result<Option<Self>> {
        Self::try_parse_with_limits(data, data_limit, usize::MAX)
    }

    /// Also bounds reconstruction-header storage before allocation.
    /// Brotli decoder state and coefficient/scan work remain separate owners.
    pub fn try_parse_with_limits(
        data: &[u8],
        data_limit: usize,
        header_limit: usize,
    ) -> Result<Option<Self>> {
        let mut budget = HeaderBudget::new(header_limit);
        let Some((header, compressed_data, expected)) =
            parse_header(data, data_limit, &mut budget)?
        else {
            return Ok(None);
        };
        let output = LimitedBytes {
            bytes: Vec::new(),
            limit: expected,
        };
        let mut data_stream = Box::new(DecompressorWriter::new(output, 4096));
        data_stream
            .write_all(compressed_data)
            .map_err(Error::Brotli)?;

        Ok(Some(Self {
            header,
            data: ReconstructionData::Streaming(data_stream),
            _workspace_charge: None,
            _auxiliary_charge: None,
        }))
    }

    /// Parses a complete reconstruction payload with bounded header, Brotli
    /// state and decompressed data on one workspace budget. State is released
    /// before returning; reconstruction group containers use the remaining
    /// budget. Coefficient grids and scan work need their own accounting.
    pub fn parse_complete(data: &[u8], data_limit: usize, workspace_limit: usize) -> Result<Self> {
        Self::parse_complete_inner(data, data_limit, workspace_limit, None, None)
    }

    /// Parse with a workspace also used by the frame and reconstruction groups.
    /// The exact decompressed output allocation has its own data limit.
    pub fn parse_complete_with_workspace(
        data: &[u8],
        data_limit: usize,
        workspace_limit: usize,
        workspace: &AllocTracker,
    ) -> Result<Self> {
        Self::parse_complete_inner(data, data_limit, workspace_limit, Some(workspace), None)
    }

    /// Charge the retained auxiliary output separately from Brotli workspace.
    pub fn parse_complete_with_budgets(
        data: &[u8],
        data_limit: usize,
        workspace_limit: usize,
        workspace: &AllocTracker,
        auxiliary: &AllocTracker,
    ) -> Result<Self> {
        Self::parse_complete_inner(
            data,
            data_limit,
            workspace_limit,
            Some(workspace),
            Some(auxiliary),
        )
    }

    fn parse_complete_inner(
        data: &[u8],
        data_limit: usize,
        workspace_limit: usize,
        workspace: Option<&AllocTracker>,
        auxiliary: Option<&AllocTracker>,
    ) -> Result<Self> {
        let mut budget = HeaderBudget::new(workspace_limit);
        budget.shared = workspace
            .map(|tracker| tracker.alloc::<u8>(0))
            .transpose()
            .map_err(|_| Error::LimitExceeded)?;
        let (header, compressed_data, expected) = parse_header(data, data_limit, &mut budget)?
            .ok_or(Error::ReconstructionDataIncomplete)?;
        let auxiliary_charge = auxiliary
            .map(|tracker| tracker.alloc::<u8>(expected))
            .transpose()
            .map_err(|_| Error::LimitExceeded)?;
        let bytes =
            bounded_brotli::inflate(compressed_data, expected, budget.remaining, workspace)?;
        let workspace_remaining = if workspace.is_some() {
            budget.remaining
        } else {
            budget
                .remaining
                .checked_sub(bytes.capacity())
                .ok_or(Error::LimitExceeded)?
        };
        Ok(Self {
            header,
            data: ReconstructionData::Complete {
                bytes,
                workspace_remaining,
            },
            _workspace_charge: budget.shared,
            _auxiliary_charge: auxiliary_charge,
        })
    }

    /// Feeds more bytes to be decompressed.
    pub fn feed_bytes(&mut self, data: &[u8]) -> Result<()> {
        match &mut self.data {
            ReconstructionData::Streaming(stream) => stream.write_all(data).map_err(Error::Brotli),
            ReconstructionData::Complete { .. } => Err(Error::InvalidData),
        }
    }

    /// Finalizes the stream and checks for potential errors.
    pub fn finalize(&mut self) -> Result<()> {
        if let ReconstructionData::Streaming(stream) = &mut self.data {
            stream.close().map_err(Error::Brotli)?;
        }

        let decompressed_len = self.data.bytes().len();
        if decompressed_len != self.header.expected_data_len() {
            tracing::error!(
                decompressed_len,
                expected = self.header.expected_data_len(),
                "Data section length of jbrd box doesn't match expected length"
            );
            return Err(Error::InvalidData);
        }

        Ok(())
    }

    /// Reports the reservation for JBR-owned frame group containers.
    /// Grid storage and scan state are separate.
    pub fn group_workspace_reservation<H: Borrow<ImageHeader> + Sync>(
        frame: &Frame<H>,
    ) -> Result<usize> {
        reconstruct::group_workspace_reservation(frame.header())
    }

    /// Write an 8-bit baseline JPEG without external metadata.
    ///
    /// Refuses a different frame or scan profile before constructing any
    /// coefficient storage or writing any bytes.
    pub fn write_baseline<H: Borrow<ImageHeader> + Sync>(
        &self,
        frame: &Frame<H>,
        pool: &jxl_threadpool::JxlThreadPool,
        writer: impl Write,
    ) -> Result<()> {
        let mut sof = self.header.markers.iter().copied().filter(|marker| {
            matches!(marker, 0xc0..=0xcf) && !matches!(marker, 0xc4 | 0xc8 | 0xcc)
        });
        if sof.next() != Some(0xc0)
            || sof.next().is_some()
            || self.header.scan_info.is_empty()
            || self
                .header
                .scan_info
                .iter()
                .any(|scan| scan.ss != 0 || scan.se != 0x3f || scan.ah != 0 || scan.al != 0)
        {
            return Err(Error::UnsupportedJpegProfile);
        }
        self.reconstruct(frame, &[], &[], &[], pool)?
            .write_baseline(writer)
    }

    /// Creates a reconstruction context with given JPEG XL frame and metadata.
    ///
    /// `icc_profile`, `exif` or `xmp` can be empty if no corresponding metadata was found.
    pub fn reconstruct<'jbrd, 'frame, 'meta, H: Borrow<ImageHeader> + Sync>(
        &'jbrd self,
        frame: &'frame Frame<H>,
        icc_profile: &'meta [u8],
        exif: &'meta [u8],
        xmp: &'meta [u8],
        pool: &jxl_threadpool::JxlThreadPool,
    ) -> Result<JpegBitstreamReconstructor<'jbrd, 'frame, 'meta, H>> {
        let workspace = match &self.data {
            ReconstructionData::Streaming(_) => None,
            ReconstructionData::Complete {
                workspace_remaining,
                ..
            } => Some(*workspace_remaining),
        };
        JpegBitstreamReconstructor::new(
            &self.header,
            self.data.bytes(),
            frame,
            icc_profile,
            exif,
            xmp,
            pool,
            workspace,
        )
    }

    pub fn header(&self) -> &JpegBitstreamHeader {
        &self.header
    }
}

fn parse_header<'a>(
    data: &'a [u8],
    data_limit: usize,
    budget: &mut HeaderBudget,
) -> Result<Option<(JpegBitstreamHeader, &'a [u8], usize)>> {
    let mut bitstream = Bitstream::new(data);
    let parsed = JpegBitstreamHeader::parse_bounded(&mut bitstream, budget);
    if budget.exhausted {
        return Err(Error::LimitExceeded);
    }
    let header = match parsed {
        Ok(header) => header,
        Err(e) if e.unexpected_eof() => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    bitstream.zero_pad_to_byte()?;
    let bytes_read = bitstream.num_read_bits() / 8;
    let compressed_data = data.get(bytes_read..).ok_or(Error::InvalidData)?;
    let expected = header.checked_data_len().ok_or(Error::LimitExceeded)?;
    if expected > data_limit {
        return Err(Error::LimitExceeded);
    }
    Ok(Some((header, compressed_data, expected)))
}

#[derive(Debug)]
pub struct JpegBitstreamHeader {
    is_gray: bool,
    markers: Vec<u8>,
    app_markers: Vec<AppMarker>,
    com_lengths: Vec<u32>,
    quant_tables: Vec<QuantTable>,
    components: Vec<Component>,
    huffman_codes: Vec<HuffmanCode>,
    scan_info: Vec<ScanInfo>,
    restart_interval: u32,
    scan_more_info: Vec<ScanMoreInfo>,
    intermarker_lengths: Vec<u32>,
    tail_data_length: u32,
    padding_bits: Option<Padding>,
}

impl Bundle for JpegBitstreamHeader {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Self::parse_bounded(bitstream, &mut HeaderBudget::new(usize::MAX))
    }
}

impl JpegBitstreamHeader {
    fn parse_bounded(
        bitstream: &mut Bitstream,
        budget: &mut HeaderBudget,
    ) -> Result<Self, jxl_bitstream::Error> {
        let is_gray = bitstream.read_bool()?;

        let mut markers = Vec::new();
        let mut num_app_markers = 0usize;
        let mut num_com_markers = 0usize;
        let mut num_scans = 0usize;
        let mut num_intermarkers = 0usize;
        let mut has_dri = false;
        while markers.last() != Some(&0xd9) {
            let marker_bits = bitstream.read_bits(6)? as u8 + 0xc0;
            match marker_bits {
                0xe0..=0xef => num_app_markers += 1,
                0xfe => num_com_markers += 1,
                0xda => num_scans += 1,
                0xff => num_intermarkers += 1,
                0xdd => has_dri = true,
                _ => {}
            }
            budget.push(&mut markers, marker_bits)?;
        }

        let app_markers =
            budget.read_vec(bitstream, num_app_markers, |bs, _| AppMarker::parse(bs, ()))?;
        let com_lengths = budget.read_vec(bitstream, num_com_markers, |bs, _| {
            bs.read_bits(16).map(|x| x + 1)
        })?;

        let num_quant_tables = bitstream.read_bits(2)? + 1;
        let quant_tables = budget.read_vec(bitstream, num_quant_tables as usize, |bs, _| {
            QuantTable::parse(bs, ())
        })?;

        let comp_type = bitstream.read_bits(2)?;
        let component_ids = match comp_type {
            0 => budget.copy_bytes(&[1u8])?,
            1 => budget.copy_bytes(&[1u8, 2, 3])?,
            2 => budget.copy_bytes(&[b'R', b'G', b'B'])?,
            3 => {
                let num_comp = bitstream.read_bits(2)? as u8 + 1;
                budget.read_vec(bitstream, num_comp as usize, |bs, _| {
                    bs.read_bits(8).map(|x| x as u8)
                })?
            }
            _ => unreachable!(),
        };
        let mut components = budget.vector::<Component>(component_ids.len())?;
        for id in component_ids {
            let q_idx = bitstream.read_bits(2)? as u8;
            components.push(Component { id, q_idx });
        }

        let num_huff = bitstream.read_u32(4, 2 + U(3), 10 + U(4), 26 + U(6))?;
        let huffman_codes = budget.read_vec(bitstream, num_huff as usize, |bs, budget| {
            // The checked Huffman parser permits at most 257 one-byte values.
            budget.charge(257)?;
            HuffmanCode::parse(bs, ())
        })?;

        let scan_info = budget.read_vec(bitstream, num_scans, ScanInfo::parse_bounded)?;
        let restart_interval = if has_dri { bitstream.read_bits(16)? } else { 0 };
        let scan_more_info = budget.read_vec(bitstream, num_scans, ScanMoreInfo::parse_bounded)?;

        let intermarker_lengths =
            budget.read_vec(bitstream, num_intermarkers, |bs, _| bs.read_bits(16))?;

        let tail_data_length = bitstream.read_u32(0, 1 + U(8), 257 + U(16), 65793 + U(22))?;

        let has_padding = bitstream.read_bool()?;
        let padding_bits = has_padding
            .then(|| Padding::parse_bounded(bitstream, budget))
            .transpose()?;

        Ok(Self {
            is_gray,
            markers,
            app_markers,
            com_lengths,
            quant_tables,
            components,
            huffman_codes,
            scan_info,
            restart_interval,
            scan_more_info,
            intermarker_lengths,
            tail_data_length,
            padding_bits,
        })
    }
}

impl JpegBitstreamHeader {
    fn checked_data_len(&self) -> Option<usize> {
        self.app_markers
            .iter()
            .filter(|marker| marker.ty == 0)
            .map(|marker| marker.length)
            .chain(self.com_lengths.iter().copied())
            .chain(self.intermarker_lengths.iter().copied())
            .chain(std::iter::once(self.tail_data_length))
            .try_fold(0usize, |total, length| {
                total.checked_add(usize::try_from(length).ok()?)
            })
    }

    fn app_data_len(&self) -> usize {
        self.app_markers
            .iter()
            .filter_map(|marker| (marker.ty == 0).then_some(marker.length as usize))
            .sum::<usize>()
    }

    fn com_data_len(&self) -> usize {
        self.com_lengths.iter().map(|&x| x as usize).sum::<usize>()
    }

    fn intermarker_data_len(&self) -> usize {
        self.intermarker_lengths
            .iter()
            .map(|&x| x as usize)
            .sum::<usize>()
    }

    fn expected_data_len(&self) -> usize {
        self.app_data_len()
            + self.com_data_len()
            + self.intermarker_data_len()
            + self.tail_data_length as usize
    }

    pub fn expected_icc_len(&self) -> usize {
        self.app_markers
            .iter()
            .filter(|am| am.ty == 1)
            .map(|am| am.length as usize - 5 - HEADER_ICC.len())
            .sum::<usize>()
    }

    pub fn expected_exif_len(&self) -> usize {
        self.app_markers
            .iter()
            .find(|am| am.ty == 2)
            .map(|am| am.length as usize - 3 - HEADER_EXIF.len())
            .unwrap_or(0)
    }

    pub fn expected_xmp_len(&self) -> usize {
        self.app_markers
            .iter()
            .find(|am| am.ty == 3)
            .map(|am| am.length as usize - 3 - HEADER_XMP.len())
            .unwrap_or(0)
    }
}

#[derive(Debug)]
struct AppMarker {
    ty: u32,
    length: u32,
}

impl Bundle for AppMarker {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Ok(Self {
            ty: bitstream.read_u32(0, 1, 2 + U(1), 4 + U(2))?,
            length: bitstream.read_bits(16)? + 1,
        })
    }
}

#[derive(Debug)]
struct QuantTable {
    precision: u8,
    index: u8,
    is_last: bool,
}

impl Bundle for QuantTable {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Ok(Self {
            precision: bitstream.read_bits(1)? as u8,
            index: bitstream.read_bits(2)? as u8,
            is_last: bitstream.read_bool()?,
        })
    }
}

#[derive(Debug)]
struct Component {
    id: u8,
    q_idx: u8,
}

#[derive(Debug)]
struct ScanInfo {
    ss: u8,
    se: u8,
    al: u8,
    ah: u8,
    component_info: Vec<ScanComponentInfo>,
    #[allow(unused)]
    last_needed_pass: u8,
}

impl Bundle for ScanInfo {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Self::parse_bounded(bitstream, &mut HeaderBudget::new(usize::MAX))
    }
}

impl ScanInfo {
    fn parse_bounded(
        bitstream: &mut Bitstream,
        budget: &mut HeaderBudget,
    ) -> Result<Self, jxl_bitstream::Error> {
        let num_comps = bitstream.read_bits(2)? as u8 + 1;
        let ss = bitstream.read_bits(6)? as u8;
        let se = bitstream.read_bits(6)? as u8;
        let al = bitstream.read_bits(4)? as u8;
        let ah = bitstream.read_bits(4)? as u8;
        let component_info = budget.read_vec(bitstream, num_comps as usize, |bs, _| {
            ScanComponentInfo::parse(bs, ())
        })?;
        let last_needed_pass = bitstream.read_u32(0, 1, 2, 3 + U(3))? as u8;
        Ok(Self {
            ss,
            se,
            ah,
            al,
            component_info,
            last_needed_pass,
        })
    }
}

impl ScanInfo {
    fn num_comps(&self) -> u8 {
        self.component_info.len() as u8
    }
}

#[derive(Debug)]
struct ScanComponentInfo {
    comp_idx: u8,
    ac_tbl_idx: u8,
    dc_tbl_idx: u8,
}

impl Bundle for ScanComponentInfo {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Ok(Self {
            comp_idx: bitstream.read_bits(2)? as u8,
            ac_tbl_idx: bitstream.read_bits(2)? as u8,
            dc_tbl_idx: bitstream.read_bits(2)? as u8,
        })
    }
}

#[derive(Debug)]
struct ScanMoreInfo {
    reset_points: Vec<u32>,
    extra_zero_runs: Vec<(u32, u32)>,
}

impl Bundle for ScanMoreInfo {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Self::parse_bounded(bitstream, &mut HeaderBudget::new(usize::MAX))
    }
}

impl ScanMoreInfo {
    fn has_reset_point(&self, block: u32) -> bool {
        self.reset_points.binary_search(&block).is_ok()
    }

    fn extra_zero_runs(&self, block: u32) -> Option<u32> {
        self.extra_zero_runs
            .binary_search_by_key(&block, |&(index, _)| index)
            .ok()
            .map(|index| self.extra_zero_runs[index].1)
    }

    fn parse_bounded(
        bitstream: &mut Bitstream,
        budget: &mut HeaderBudget,
    ) -> Result<Self, jxl_bitstream::Error> {
        let num_reset_points = bitstream.read_u32(0, 1 + U(2), 4 + U(4), 20 + U(16))?;
        let mut last_block_idx: Option<u32> = None;
        let mut reset_points = budget.vector(num_reset_points as usize)?;
        for _ in 0..num_reset_points {
            let diff = bitstream.read_u32(0, 1 + U(3), 9 + U(5), 41 + U(28))?;
            let block_idx = if let Some(last_block_idx) = last_block_idx {
                last_block_idx.saturating_add(diff + 1)
            } else {
                diff
            };
            if block_idx > (3 << 26) {
                tracing::error!(value = block_idx, "reset_points too large");
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "reset_points too large",
                ));
            }
            last_block_idx = Some(block_idx);
            reset_points.push(block_idx);
        }

        let num_extra_zero_runs = bitstream.read_u32(0, 1 + U(2), 4 + U(4), 20 + U(16))?;
        let mut last_block_idx: Option<u32> = None;
        let mut extra_zero_runs = budget.vector(num_extra_zero_runs as usize)?;
        for _ in 0..num_extra_zero_runs {
            let ExtraZeroRun {
                num_runs,
                run_length,
            } = ExtraZeroRun::parse(bitstream, ())?;
            let block_idx = if let Some(last_block_idx) = last_block_idx {
                last_block_idx.saturating_add(run_length + 1)
            } else {
                run_length
            };
            if block_idx > (3 << 26) {
                tracing::error!(block_idx, "extra_zero_runs.block_idx too large");
                return Err(jxl_bitstream::Error::ValidationFailed(
                    "extra_zero_runs.block_idx too large",
                ));
            }
            last_block_idx = Some(block_idx);
            extra_zero_runs.push((block_idx, num_runs));
        }

        Ok(Self {
            reset_points,
            extra_zero_runs,
        })
    }
}

#[derive(Debug)]
struct ExtraZeroRun {
    num_runs: u32,
    run_length: u32,
}

impl Bundle for ExtraZeroRun {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Ok(Self {
            num_runs: bitstream.read_u32(1, 2 + U(2), 5 + U(4), 20 + U(8))?,
            run_length: bitstream.read_u32(0, 1 + U(3), 9 + U(5), 41 + U(28))?,
        })
    }
}

#[derive(Debug)]
struct Padding {
    bits: Vec<u8>,
}

impl Bundle for Padding {
    type Error = jxl_bitstream::Error;

    fn parse(bitstream: &mut Bitstream, _: ()) -> Result<Self, Self::Error> {
        Self::parse_bounded(bitstream, &mut HeaderBudget::new(usize::MAX))
    }
}

impl Padding {
    fn parse_bounded(
        bitstream: &mut Bitstream,
        budget: &mut HeaderBudget,
    ) -> Result<Self, jxl_bitstream::Error> {
        let num_bits = bitstream.read_bits(24)?;
        let full_bytes = num_bits / 8;
        let extra_bits = num_bits % 8;
        let mut bits = budget.vector::<u8>(full_bytes as usize + (extra_bits != 0) as usize)?;
        for _ in 0..full_bytes {
            bits.push(bitstream.read_bits(8)? as u8);
        }
        if extra_bits != 0 {
            bits.push(bitstream.read_bits(extra_bits as usize)? as u8);
        }

        Ok(Self { bits })
    }
}

#[cfg(test)]
mod bounded_output_tests {
    use super::{HeaderBudget, LimitedBytes, ScanMoreInfo};
    use std::io::Write;

    #[test]
    fn header_vector_accepts_exact_limit_and_refuses_one_byte_over() {
        let bytes = 3 * std::mem::size_of::<(u32, u32)>();
        let mut exact = HeaderBudget::new(bytes);
        assert!(exact.vector::<(u32, u32)>(3).is_ok());
        assert_eq!(exact.remaining, 0);

        let mut short = HeaderBudget::new(bytes - 1);
        assert!(short.vector::<(u32, u32)>(3).is_err());
        assert!(short.exhausted);
        assert_eq!(short.remaining, bytes - 1);
    }

    #[test]
    fn scan_metadata_resolves_only_matching_blocks() {
        let metadata = ScanMoreInfo {
            reset_points: vec![1, 4, 9],
            extra_zero_runs: vec![(2, 5), (5, 2), (8, 1)],
        };
        assert!(metadata.has_reset_point(4));
        assert!(!metadata.has_reset_point(5));
        assert_eq!(metadata.extra_zero_runs(5), Some(2));
        assert_eq!(metadata.extra_zero_runs(4), None);
    }

    #[test]
    fn exact_limit_accepts_and_one_byte_over_refuses_before_copy() -> std::io::Result<()> {
        let mut output = LimitedBytes {
            bytes: Vec::new(),
            limit: 3,
        };
        output.write_all(&[1, 2, 3])?;
        let capacity = output.bytes.capacity();
        assert!(output.write_all(&[4]).is_err());
        assert_eq!(output.bytes, [1, 2, 3]);
        assert_eq!(output.bytes.capacity(), capacity);
        Ok(())
    }
}
