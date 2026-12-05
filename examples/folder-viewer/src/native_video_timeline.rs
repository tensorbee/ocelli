//! Native playback's decode-order index and conservative retained-surface count.
use crate::native_video_session::NativeDecodeError;
use ocelli_codec::video::Sample;

pub(crate) struct NativeTimeline {
    /// Decode position to presentation sample index.
    decode_to_sample: Vec<usize>,
    /// Maximum already decoded presentations beyond the current request.
    pending_surfaces: usize,
}

impl NativeTimeline {
    pub(crate) fn new(
        decode_positions: impl ExactSizeIterator<Item = usize>,
        declared_reorder: usize,
    ) -> Result<Self, NativeDecodeError> {
        let count = decode_positions.len();
        if count == 0 {
            return Err(NativeDecodeError::Invalid);
        }
        let mut decode_to_sample = Vec::new();
        decode_to_sample
            .try_reserve_exact(count)
            .map_err(|_| NativeDecodeError::Busy)?;
        decode_to_sample.resize(count, usize::MAX);

        let mut submitted_through = 0;
        let mut pending_surfaces = declared_reorder;
        for (presentation, decode) in decode_positions.enumerate() {
            let slot = decode_to_sample
                .get_mut(decode)
                .filter(|slot| **slot == usize::MAX)
                .ok_or(NativeDecodeError::Invalid)?;
            *slot = presentation;

            submitted_through = submitted_through.max(decode + 1);
            // The submitted prefix contains all requested presentations and
            // every future surface decoded while reaching that prefix.
            pending_surfaces = pending_surfaces.max(submitted_through - (presentation + 1));
        }

        Ok(Self {
            decode_to_sample,
            pending_surfaces,
        })
    }

    pub(crate) fn presentation(&self, decode: usize) -> Option<usize> {
        self.decode_to_sample.get(decode).copied()
    }

    pub(crate) fn start_point(&self, samples: &[Sample], decode: usize) -> Option<usize> {
        self.decode_to_sample
            .get(..=decode)?
            .iter()
            .rposition(|&presentation| {
                samples
                    .get(presentation)
                    .is_some_and(|sample| sample.starts_decode)
            })
    }

    pub(crate) fn heap_bytes(&self) -> usize {
        self.decode_to_sample.capacity() * size_of::<usize>()
    }

    pub(crate) fn pending_surfaces(&self) -> usize {
        self.pending_surfaces
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_native_timeline_reserves_the_future_presentations() -> Result<(), NativeDecodeError> {
        // At presentation frame 1 the decoder has already produced frames
        // 3 and 4. Later requests still display each sample once.
        let timeline = NativeTimeline::new([0, 3, 4, 1, 2, 5].into_iter(), 0)?;
        assert_eq!(timeline.pending_surfaces(), 2);
        assert_eq!(
            (0..6)
                .filter_map(|decode| timeline.presentation(decode))
                .collect::<Vec<_>>(),
            [0, 3, 4, 1, 2, 5]
        );
        assert_eq!(
            NativeTimeline::new([0, 1].into_iter(), 3)?.pending_surfaces(),
            3
        );
        assert!(matches!(
            NativeTimeline::new([0, 0].into_iter(), 0),
            Err(NativeDecodeError::Invalid)
        ));
        Ok(())
    }
}
