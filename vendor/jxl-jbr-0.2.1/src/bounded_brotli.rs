use std::sync::atomic::{AtomicUsize, Ordering};

use brotli_decompressor::{
    ExactStreamError, ExactStreamWorkspace, decompress_exact_with_workspace,
};

use jxl_grid::AllocTracker;

use crate::{Error, Result};

struct Budget<'a> {
    remaining: AtomicUsize,
    workspace: Option<&'a AllocTracker>,
}

impl ExactStreamWorkspace for Budget<'_> {
    fn reserve(&self, bytes: usize) -> bool {
        if self
            .remaining
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |available| {
                available.checked_sub(bytes)
            })
            .is_err()
        {
            return false;
        }
        if let Some(workspace) = self.workspace
            && workspace.reserve_bytes(bytes).is_err()
        {
            self.remaining.fetch_add(bytes, Ordering::Relaxed);
            return false;
        }
        true
    }

    fn refund(&self, bytes: usize) {
        if let Some(workspace) = self.workspace {
            workspace.refund_bytes(bytes);
        }
        self.remaining.fetch_add(bytes, Ordering::Relaxed);
    }
}

pub(super) fn inflate(
    input: &[u8],
    length: usize,
    workspace_limit: usize,
    workspace: Option<&AllocTracker>,
) -> Result<Vec<u8>> {
    let budget = Budget {
        remaining: AtomicUsize::new(workspace_limit),
        workspace,
    };
    // Without a shared tracker, the caller's workspace also covers the
    // output. With one, auxiliary bytes have already been bounded separately.
    if workspace.is_none() && !budget.reserve(length) {
        return Err(Error::LimitExceeded);
    }
    let mut values = Vec::new();
    values
        .try_reserve_exact(length)
        .map_err(|_| Error::LimitExceeded)?;
    values.resize(length, 0);
    decompress_exact_with_workspace(input, &mut values, &budget).map_err(|error| match error {
        ExactStreamError::LimitExceeded => Error::LimitExceeded,
        ExactStreamError::InvalidData => Error::InvalidData,
    })?;
    Ok(values)
}
