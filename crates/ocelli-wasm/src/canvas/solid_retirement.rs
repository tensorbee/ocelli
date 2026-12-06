//! Completion accounting for the volume table's current device.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use ocelli_render::{DeviceState, GpuContext};
use wasm_bindgen::JsCast;
use web_sys::{OffscreenCanvas, WebGl2RenderingContext, WebGlSync};

use crate::volume::VolumeRefusal;

#[derive(Default)]
pub(super) struct SolidRetirement {
    submission: u64,
    uploading: usize,
    submitted: usize,
    fenced: Option<(usize, Completion)>,
}

impl SolidRetirement {
    pub(super) fn bytes(&self) -> Result<usize, VolumeRefusal> {
        self.uploading
            .checked_add(self.submitted)
            .and_then(|bytes| {
                bytes.checked_add(self.fenced.as_ref().map_or(0, |(bytes, _)| *bytes))
            })
            .ok_or(VolumeRefusal::SegBudget)
    }

    pub(super) fn observe_submission(&mut self, submission: u64) -> Result<(), VolumeRefusal> {
        if self.submission != submission {
            self.submitted = self
                .submitted
                .checked_add(self.uploading)
                .ok_or(VolumeRefusal::SegBudget)?;
            self.uploading = 0;
            self.submission = submission;
        }
        Ok(())
    }

    /// The next normal graph submit must occur before these writes can be fenced.
    pub(super) fn add_upload(&mut self, bytes: usize) -> Result<(), VolumeRefusal> {
        self.uploading = self
            .uploading
            .checked_add(bytes)
            .ok_or(VolumeRefusal::SegBudget)?;
        Ok(())
    }

    pub(super) const fn has_pending_writes(&self) -> bool {
        self.uploading != 0
    }

    /// A removed resource can be held by both earlier draws and pending writes.
    /// Charge it once, behind the last possible use.
    pub(super) fn retire(
        &mut self,
        bytes: usize,
        pending_write: bool,
    ) -> Result<(), VolumeRefusal> {
        if pending_write {
            return self.add_upload(bytes);
        }
        self.submitted = self
            .submitted
            .checked_add(bytes)
            .ok_or(VolumeRefusal::SegBudget)?;
        Ok(())
    }

    pub(super) fn poll(&mut self, context: &GpuContext, webgl: Option<&OffscreenCanvas>) {
        if matches!(context.state(), DeviceState::Lost(_)) {
            // Installation retires the whole old generation with its graph.
            return;
        }
        if self.fenced.as_ref().is_some_and(|(_, fence)| fence.done()) {
            self.fenced = None;
        }
        if self.fenced.is_none()
            && self.submitted != 0
            && let Some(fence) = Completion::begin(context, webgl)
        {
            self.fenced = Some((std::mem::take(&mut self.submitted), fence));
        }
    }
}

enum Completion {
    WebGpu(Arc<AtomicBool>),
    WebGl(WebGlFence),
}

impl Completion {
    fn begin(context: &GpuContext, webgl: Option<&OffscreenCanvas>) -> Option<Self> {
        if let Some(canvas) = webgl {
            // The volume adapter already opened this exact context. Calling
            // getContext again retrieves it without changing its attributes.
            let context = canvas
                .get_context("webgl2")
                .ok()??
                .dyn_into::<WebGl2RenderingContext>()
                .ok()?;
            let sync = context.fence_sync(WebGl2RenderingContext::SYNC_GPU_COMMANDS_COMPLETE, 0)?;
            // The graph flushed before this fence was inserted.
            context.flush();
            Some(Self::WebGl(WebGlFence { context, sync }))
        } else {
            let done = Arc::new(AtomicBool::new(false));
            let signal = Arc::clone(&done);
            context.queue().on_submitted_work_done(move || {
                signal.store(true, Ordering::Release);
            });
            Some(Self::WebGpu(done))
        }
    }

    fn done(&self) -> bool {
        match self {
            Self::WebGpu(done) => done.load(Ordering::Acquire),
            Self::WebGl(fence) => matches!(
                fence.context.client_wait_sync_with_u32(&fence.sync, 0, 0),
                WebGl2RenderingContext::ALREADY_SIGNALED
                    | WebGl2RenderingContext::CONDITION_SATISFIED
            ),
        }
    }
}

struct WebGlFence {
    context: WebGl2RenderingContext,
    sync: WebGlSync,
}

impl Drop for WebGlFence {
    fn drop(&mut self) {
        self.context.delete_sync(Some(&self.sync));
    }
}
