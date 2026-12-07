//! A common allocator type for the safe writer and a checked exact stream.

use core::mem::size_of;
use core::sync::atomic::{AtomicBool, Ordering};
use std::boxed::Box;
use std::vec::Vec;

use crate::{
  Allocator, BrotliDecompressStream, BrotliResult, BrotliState, SliceWrapper, SliceWrapperMut,
  StandardAlloc,
};

/// A shared bound on the decoder's requested live storage.
pub trait ExactStreamWorkspace: Sync {
  /// Reserve bytes, returning false when the workspace cannot supply them.
  fn reserve(&self, bytes: usize) -> bool;

  /// Refund exactly one successful reservation.
  fn refund(&self, bytes: usize);
}

/// Refusal from the strict, exact-length stream reader.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExactStreamError {
  /// The workspace or output ceiling refused an operation.
  LimitExceeded,
  /// The stream did not end with exactly the specified input and output.
  InvalidData,
}

struct Reservation<'a> {
  workspace: &'a dyn ExactStreamWorkspace,
  bytes: usize,
}

impl<'a> Reservation<'a> {
  fn new(workspace: &'a dyn ExactStreamWorkspace, bytes: usize) -> Option<Self> {
    workspace.reserve(bytes).then(|| Self { workspace, bytes })
  }
}

impl Drop for Reservation<'_> {
  fn drop(&mut self) {
    self.workspace.refund(self.bytes);
  }
}

struct Checked<'a> {
  workspace: &'a dyn ExactStreamWorkspace,
  exhausted: AtomicBool,
}

pub(crate) struct StreamAlloc<'a> {
  checked: Option<&'a Checked<'a>>,
}

impl StreamAlloc<'static> {
  pub(crate) fn ordinary() -> Self {
    Self { checked: None }
  }
}

pub(crate) struct StreamMemory<'a, T> {
  values: Vec<T>,
  _reservation: Option<Reservation<'a>>,
}

impl<T> Default for StreamMemory<'_, T> {
  fn default() -> Self {
    Self {
      values: Vec::new(),
      _reservation: None,
    }
  }
}

impl<T: Clone + Default> StreamMemory<'static, T> {
  pub(crate) fn from_standard(memory: <StandardAlloc as Allocator<T>>::AllocatedMemory) -> Self {
    let values: Box<[T]> = memory.into();
    Self {
      values: values.into_vec(),
      _reservation: None,
    }
  }
}

impl<T> SliceWrapper<T> for StreamMemory<'_, T> {
  fn slice(&self) -> &[T] {
    &self.values
  }
}

impl<T> SliceWrapperMut<T> for StreamMemory<'_, T> {
  fn slice_mut(&mut self) -> &mut [T] {
    &mut self.values
  }
}

impl<'a, T: Clone + Default> Allocator<T> for StreamAlloc<'a> {
  type AllocatedMemory = StreamMemory<'a, T>;

  fn alloc_cell(&mut self, count: usize) -> Self::AllocatedMemory {
    let Some(checked) = self.checked else {
      return StreamMemory::from_standard(StandardAlloc::default().alloc_cell(count));
    };
    let reserved = count
      .checked_mul(size_of::<T>())
      .and_then(|bytes| Reservation::new(checked.workspace, bytes))
      .and_then(|reservation| {
        let mut values = Vec::new();
        values.try_reserve_exact(count).ok()?;
        values.resize(count, T::default());
        Some(StreamMemory {
          values,
          _reservation: Some(reservation),
        })
      });
    reserved.unwrap_or_else(|| {
      checked.exhausted.store(true, Ordering::Relaxed);
      StreamMemory::default()
    })
  }

  fn free_cell(&mut self, memory: Self::AllocatedMemory) {
    drop(memory);
  }
}

type StreamState<'a> = BrotliState<StreamAlloc<'a>, StreamAlloc<'a>, StreamAlloc<'a>>;

/// Decompress a complete strict Brotli stream to the caller's exact output.
///
/// The caller retains its input and output storage. This operation reserves
/// the state and all of its backing allocations before using them.
pub fn decompress_exact_with_workspace(
  input: &[u8],
  output: &mut [u8],
  workspace: &dyn ExactStreamWorkspace,
) -> Result<(), ExactStreamError> {
  let checked = Checked {
    workspace,
    exhausted: AtomicBool::new(false),
  };
  let _state = Reservation::new(workspace, size_of::<StreamState<'_>>())
    .ok_or(ExactStreamError::LimitExceeded)?;
  let alloc = || StreamAlloc {
    checked: Some(&checked),
  };
  let mut state = StreamState::new_strict(alloc(), alloc(), alloc());
  if checked.exhausted.load(Ordering::Relaxed) {
    return Err(ExactStreamError::LimitExceeded);
  }
  let mut available_input = input.len();
  let mut available_output = output.len();
  let mut input_offset = 0;
  let mut output_offset = 0;
  let mut total_output = 0;
  let result = BrotliDecompressStream(
    &mut available_input,
    &mut input_offset,
    input,
    &mut available_output,
    &mut output_offset,
    output,
    &mut total_output,
    &mut state,
  );
  if checked.exhausted.load(Ordering::Relaxed) || matches!(result, BrotliResult::NeedsMoreOutput) {
    return Err(ExactStreamError::LimitExceeded);
  }
  if !matches!(result, BrotliResult::ResultSuccess)
    || available_input != 0
    || output_offset != output.len()
  {
    return Err(ExactStreamError::InvalidData);
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use core::sync::atomic::{AtomicUsize, Ordering};
  use std::io::Write;

  use super::{decompress_exact_with_workspace, ExactStreamError, ExactStreamWorkspace};
  use crate::{Allocator, DecompressorWriter, StandardAlloc};

  // "ordinary Brotli fixture\n", encoded with the existing Brotli CLI.
  const ENCODED: &[u8] = &[
    143, 11, 128, 111, 114, 100, 105, 110, 97, 114, 121, 32, 66, 114, 111, 116, 108, 105, 32, 102,
    105, 120, 116, 117, 114, 101, 10, 3,
  ];
  const PLAIN: &[u8; 24] = b"ordinary Brotli fixture\n";

  struct Meter {
    live: AtomicUsize,
    peak: AtomicUsize,
    limit: usize,
  }

  impl Meter {
    fn new(limit: usize) -> Self {
      Self {
        live: AtomicUsize::new(0),
        peak: AtomicUsize::new(0),
        limit,
      }
    }
  }

  impl ExactStreamWorkspace for Meter {
    fn reserve(&self, bytes: usize) -> bool {
      let reserved = self
        .live
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
          used.checked_add(bytes).filter(|&next| next <= self.limit)
        });
      match reserved {
        Ok(used) => {
          self.peak.fetch_max(used + bytes, Ordering::Relaxed);
          true
        }
        Err(_) => false,
      }
    }

    fn refund(&self, bytes: usize) {
      assert!(self
        .live
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
          used.checked_sub(bytes)
        })
        .is_ok());
    }
  }

  #[test]
  fn safe_writer_preserves_chunking_and_dictionary_type() -> std::io::Result<()> {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<DecompressorWriter<std::vec::Vec<u8>>>();
    let mut dictionary =
      <StandardAlloc as Allocator<u8>>::alloc_cell(&mut StandardAlloc::default(), 3);
    use crate::SliceWrapperMut;
    dictionary.slice_mut().copy_from_slice(b"box");
    let mut writer =
      DecompressorWriter::new_with_custom_dictionary(std::vec::Vec::new(), 3, dictionary);
    for packet in ENCODED.chunks(2) {
      writer.write_all(packet)?;
    }
    writer.flush()?;
    writer.close()?;
    assert_eq!(writer.into_inner().expect("closed writer"), PLAIN);
    Ok(())
  }

  #[test]
  fn checked_stream_uses_exact_peak_and_refunds_on_refusal() {
    let mut output = [0; PLAIN.len()];
    let measuring = Meter::new(1024 * 1024);
    assert_eq!(
      decompress_exact_with_workspace(ENCODED, &mut output, &measuring),
      Ok(())
    );
    assert_eq!(&output, PLAIN);
    assert_eq!(measuring.live.load(Ordering::Relaxed), 0);
    let peak = measuring.peak.load(Ordering::Relaxed);
    assert!(peak > 1);

    let one_byte_short = Meter::new(peak - 1);
    assert_eq!(
      decompress_exact_with_workspace(ENCODED, &mut output, &one_byte_short),
      Err(ExactStreamError::LimitExceeded)
    );
    assert_eq!(one_byte_short.live.load(Ordering::Relaxed), 0);
    let exact = Meter::new(peak);
    assert_eq!(
      decompress_exact_with_workspace(ENCODED, &mut output, &exact),
      Ok(())
    );
    assert_eq!(exact.live.load(Ordering::Relaxed), 0);
    assert_eq!(&output, PLAIN);
  }
}
