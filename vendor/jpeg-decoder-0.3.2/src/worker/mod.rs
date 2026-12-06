mod immediate;
mod multithreaded;
#[cfg(all(
    not(any(target_arch = "asmjs", target_arch = "wasm32")),
    feature = "rayon"
))]
mod rayon;

use crate::decoder::{choose_color_convert_func, ColorTransform};
use crate::error::Result;
use crate::parser::{Component, Dimensions};
use crate::upsampler::Upsampler;

use alloc::vec::Vec;
use core::cell::RefCell;

pub struct RowData {
    pub index: usize,
    pub component: Component,
    pub quantization_table: [u16; 64],
}

pub trait Worker {
    fn start(&mut self, row_data: RowData) -> Result<()>;
    fn append_row(&mut self, row: (usize, Vec<i16>)) -> Result<()>;
    fn get_result(&mut self, index: usize) -> Result<Vec<u8>>;
    /// Default implementation for spawning multiple tasks.
    fn append_rows(&mut self, row: &mut dyn Iterator<Item = (usize, Vec<i16>)>) -> Result<()> {
        for item in row {
            self.append_row(item)?;
        }
        Ok(())
    }
}

#[allow(dead_code)]
pub enum PreferWorkerKind {
    Immediate,
    Multithreaded,
}

#[derive(Default)]
pub struct WorkerScope {
    inner: core::cell::RefCell<Option<WorkerScopeInner>>,
}

enum WorkerScopeInner {
    #[cfg(all(
        not(any(target_arch = "asmjs", target_arch = "wasm32")),
        feature = "rayon"
    ))]
    Rayon(Box<rayon::Scoped>),
    #[cfg(not(any(target_arch = "asmjs", target_arch = "wasm32")))]
    Multithreaded(multithreaded::MpscWorker),
    Immediate(immediate::ImmediateWorker),
}

impl WorkerScope {
    pub(crate) fn workspace_metadata_bytes() -> usize {
        // A constructed immediate worker and the scope retaining it are
        // conservatively counted together.
        std::mem::size_of::<Self>() + std::mem::size_of::<immediate::ImmediateWorker>()
    }

    pub fn with<T>(with: impl FnOnce(&Self) -> T) -> T {
        with(&WorkerScope {
            inner: RefCell::default(),
        })
    }

    pub fn get_or_init_worker<T>(
        &self,
        prefer: PreferWorkerKind,
        f: impl FnOnce(&mut dyn Worker) -> T,
    ) -> T {
        let mut inner = self.inner.borrow_mut();
        let inner = inner.get_or_insert_with(move || match prefer {
            #[cfg(all(
                not(any(target_arch = "asmjs", target_arch = "wasm32")),
                feature = "rayon"
            ))]
            PreferWorkerKind::Multithreaded => WorkerScopeInner::Rayon(Default::default()),
            #[allow(unreachable_patterns)]
            #[cfg(not(any(target_arch = "asmjs", target_arch = "wasm32")))]
            PreferWorkerKind::Multithreaded => WorkerScopeInner::Multithreaded(Default::default()),
            _ => WorkerScopeInner::Immediate(Default::default()),
        });

        f(match &mut *inner {
            #[cfg(all(
                not(any(target_arch = "asmjs", target_arch = "wasm32")),
                feature = "rayon"
            ))]
            WorkerScopeInner::Rayon(worker) => worker.as_mut(),
            #[cfg(not(any(target_arch = "asmjs", target_arch = "wasm32")))]
            WorkerScopeInner::Multithreaded(worker) => worker,
            WorkerScopeInner::Immediate(worker) => worker,
        })
    }
}

pub fn compute_image_parallel(
    components: &[Component],
    data: Vec<Vec<u8>>,
    output_size: Dimensions,
    color_transform: ColorTransform,
) -> Result<Vec<u8>> {
    #[cfg(all(
        not(any(target_arch = "asmjs", target_arch = "wasm32")),
        feature = "rayon"
    ))]
    return rayon::compute_image_parallel(components, data, output_size, color_transform);

    #[allow(unreachable_code)]
    compute_image_single(components, data, output_size, color_transform)
}

pub(crate) fn compute_image_single(
    components: &[Component],
    data: Vec<Vec<u8>>,
    output_size: Dimensions,
    color_transform: ColorTransform,
) -> Result<Vec<u8>> {
    let color_convert = choose_color_convert_func(components.len(), color_transform)?;
    let upsampler = Upsampler::new(components, output_size.width, output_size.height)?;
    let line_size = output_size.width as usize * components.len();
    let output_bytes = line_size
        .checked_mul(usize::from(output_size.height))
        .ok_or_else(crate::scratch::allocation_refused)?;
    let mut image = crate::scratch::zeroed(output_bytes)?;
    for (row, line) in image.chunks_mut(line_size).enumerate() {
        upsampler.upsample_and_interleave_row(
            &data,
            row,
            output_size.width as usize,
            line,
            color_convert,
        )?;
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::{immediate::ImmediateWorker, Component, Dimensions, RowData, Worker};
    use crate::Error;
    use std::io;

    fn overflowing_plane() -> RowData {
        RowData {
            index: 0,
            component: Component {
                identifier: 1,
                horizontal_sampling_factor: 1,
                vertical_sampling_factor: 1,
                quantization_table_index: 0,
                dct_scale: usize::MAX,
                size: Dimensions {
                    width: 1,
                    height: 1,
                },
                block_size: Dimensions {
                    width: 1,
                    height: 1,
                },
            },
            quantization_table: [1; 64],
        }
    }

    #[test]
    fn immediate_worker_refuses_overflow_before_starting_plane() {
        let mut worker = ImmediateWorker::default();
        assert!(matches!(worker.start(overflowing_plane()),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::OutOfMemory));
        assert!(worker.get_result(0).unwrap().is_empty());
    }

    #[cfg(not(any(target_arch = "asmjs", target_arch = "wasm32")))]
    #[test]
    fn threaded_worker_returns_plane_reservation_failure_to_caller() {
        let mut worker = super::multithreaded::MpscWorker::default();
        worker.start(overflowing_plane()).unwrap();
        assert!(matches!(worker.get_result(0),
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::OutOfMemory));
    }
}
