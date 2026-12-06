use alloc::vec::Vec;
use std::io;

use crate::error::{Error, Result};

pub(crate) fn allocation_refused() -> Error {
    Error::Io(io::Error::from(io::ErrorKind::OutOfMemory))
}

pub(crate) fn reserved<T>(length: usize) -> Result<Vec<T>> {
    let mut buffer = Vec::new();
    buffer
        .try_reserve_exact(length)
        .map_err(|_| allocation_refused())?;
    Ok(buffer)
}

pub(crate) fn zeroed<T: Clone + Default>(length: usize) -> Result<Vec<T>> {
    let mut buffer = reserved(length)?;
    buffer.resize(length, T::default());
    Ok(buffer)
}

pub(crate) fn copied<T: Clone>(source: &[T]) -> Result<Vec<T>> {
    let mut buffer = reserved(source.len())?;
    buffer.extend_from_slice(source);
    Ok(buffer)
}

/// Upper bound on the non-sample buffers of the synchronous baseline route.
pub(crate) fn parser_reservation(decoder_bytes: usize) -> Result<usize> {
    use crate::decoder::MAX_COMPONENTS;
    use crate::huffman::{HuffmanDecoder, HuffmanTable};
    use crate::parser::{Component, FrameInfo, ScanInfo, SKIP_BYTES_SCRATCH};
    use crate::upsampler::Upsampler;
    use crate::worker::WorkerScope;
    use std::mem::size_of;

    // Eight active and eight staged Huffman tables may overlap. Decoder
    // storage includes its active table structs. Allow two additional
    // table-sized temporaries for construction and transfer, and separate
    // the code lengths, codes and incoming or copied values from those structs.
    let tables = 10 * size_of::<Option<HuffmanTable>>() + (16 + 5) * 256;
    // A SOF component count is one byte. Its vector is fallible and the
    // admitted frame, scan and upsampler each use at most four components.
    let frame_and_scan = size_of::<FrameInfo>()
        + size_of::<ScanInfo>()
        + (usize::from(u8::MAX) + 2 * MAX_COMPONENTS) * size_of::<Component>()
        + 3 * MAX_COMPONENTS * size_of::<usize>();
    let sample_array_headers =
        MAX_COMPONENTS * (3 * size_of::<Vec<u8>>() + size_of::<Vec<u16>>() + size_of::<Vec<i16>>());
    [
        decoder_bytes,
        tables,
        frame_and_scan,
        sample_array_headers,
        Upsampler::workspace_metadata_bytes(),
        WorkerScope::workspace_metadata_bytes(),
        size_of::<HuffmanDecoder>(),
        SKIP_BYTES_SCRATCH,
    ]
    .into_iter()
    .try_fold(0usize, usize::checked_add)
    .ok_or_else(allocation_refused)
}

pub(crate) fn sample_peak(frame: &crate::parser::FrameInfo) -> Result<usize> {
    fn peak(frame: &crate::parser::FrameInfo) -> Option<usize> {
        let mut planes = 0usize;
        let mut rows = 0usize;
        let mut largest_row = 0;
        let mut widest_component = 0;
        let mut largest_hsampling = 0;
        for component in &frame.components {
            let width = usize::from(component.block_size.width);
            let height = usize::from(component.block_size.height);
            let scale = component.dct_scale;
            let plane = width
                .checked_mul(height)?
                .checked_mul(scale)?
                .checked_mul(scale)?;
            let row = width
                .checked_mul(usize::from(component.vertical_sampling_factor))?
                .checked_mul(64 * std::mem::size_of::<i16>())?;
            planes = planes.checked_add(plane)?;
            rows = rows.checked_add(row)?;
            largest_row = largest_row.max(row);
            widest_component = widest_component.max(usize::from(component.size.width));
            largest_hsampling =
                largest_hsampling.max(usize::from(component.horizontal_sampling_factor));
        }
        // The immediate worker consumes the replaced row before processing the next.
        let scan = rows.checked_add(largest_row)?;
        // Grayscale compacts and returns its plane in the same backing buffer.
        let colour = if frame.components.len() == 1 {
            0
        } else {
            let lines = widest_component.checked_mul(largest_hsampling)?;
            let output = usize::from(frame.output_size.width)
                .checked_mul(usize::from(frame.output_size.height))?;
            output
                .checked_add(lines)?
                .checked_mul(frame.components.len())?
        };
        planes.checked_add(scan.max(colour))
    }
    peak(frame).ok_or_else(allocation_refused)
}

#[cfg(test)]
mod tests {
    use super::{io, zeroed, Error};

    #[test]
    fn coefficient_and_sample_reservations_refuse_capacity_overflow() {
        assert_eq!(zeroed::<i16>(4).unwrap(), [0; 4]);
        assert_eq!(zeroed::<u8>(3).unwrap(), [0; 3]);
        assert!(matches!(zeroed::<i16>(usize::MAX),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::OutOfMemory));
        assert!(matches!(zeroed::<u8>(usize::MAX),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::OutOfMemory));
    }
}
