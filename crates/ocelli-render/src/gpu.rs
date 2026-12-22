//! The one place a device and a queue are held together.
//!
//! HLD section 31, on `ocelli-compute`:
//!
//! > **Shares the renderer's device.** ocelli-compute never creates a
//! > wgpu::Device; it borrows the one ocelli-render owns. Two devices cannot
//! > share textures, which would defeat the entire point.
//!
//! That is the whole contract. This module is what makes it a mechanism rather
//! than a sentence, and `ci/check-device-ownership.sh` covers the case the
//! type system cannot, which is a crate creating a device it never puts in a
//! `GpuContext` at all.

use std::sync::{Arc, Mutex, PoisonError};

use wgpu::{CommandEncoder, Device, DeviceLostReason, Queue};

use crate::caps::{Caps, compute_available, recovers_from};
use crate::probe::ResolvedAdapter;

/// Why a device could not be opened, or could not be rebuilt.
///
/// `thiserror` in a core crate is HLD section 23's first sentence, and
/// `ocelli-compute`'s `ComputeError` already sets the shape. **None of these is
/// a boundary error code.** Section 23's stable numeric codes live on
/// `ocelli_core::ErrorCode` and are what the shell switches on. This type is
/// internal to the renderer, and a device failure reaches the shell as a
/// viewport-level error state through whatever F-038 and F-039 build, never as
/// a silent blank canvas.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DeviceError {
    /// The adapter refused to open a device.
    ///
    /// The text is wgpu's `RequestDeviceError` rendered through `Display`,
    /// which is the only access that type gives to its reason. It is
    /// diagnostic and explicitly unstable, so it is for a human and is never
    /// matched on, which is the same contract `caps::FailedAdapter::reason`
    /// already carries.
    #[error("the adapter did not open a device: {0}")]
    Refused(String),

    /// The fresh adapter the browser answered with does not match the
    /// resolved candidate's facts, full limits and full feature set, so it
    /// may not open the session's device, the lead ruling after slice D
    /// review pass 3, widened to limits and features by pass 4's S2. The
    /// tier was decided on the candidate's facts and must never change
    /// silently, D-07. The text names both adapters' own facts, which is
    /// stable diagnostic text, not the raw exception text
    /// [`DeviceError::Refused`] carries.
    #[error("the fresh adapter is not the resolved candidate: {candidate} then {fresh}")]
    FreshAdapterMismatch {
        /// The resolved candidate's backend and name.
        candidate: String,
        /// The fresh adapter's backend and name.
        fresh: String,
    },

    /// Recovery was requested on a device that has not been lost.
    ///
    /// A separate arm from [`DeviceError::Unrecoverable`] on purpose. "There
    /// is nothing to recover" and "this loss is not the kind we rebuild from"
    /// are different answers, and collapsing them would let a caller that
    /// recovers on a timer look like it was handling a loss.
    #[error("the device has not been lost, so there is nothing to recover")]
    NotLost,

    /// The device was lost for a reason this project does not rebuild from.
    ///
    /// Today that is `Destroyed` alone. See [`crate::caps::recovers_from`] for
    /// the two-row table and why a destroy is the caller's own teardown.
    #[error("a device lost by {0:?} is not rebuilt, see caps::recovers_from")]
    Unrecoverable(DeviceLostReason),
}

/// Why a surface could not be attached or configured.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SurfaceError {
    /// `create_surface` failed. The text is wgpu's diagnostic.
    #[error("the surface could not be created: {0}")]
    Create(String),
    /// Width or height is 0, and configuring a surface of that size panics.
    #[error("a surface extent is empty")]
    EmptyExtent,
    /// An axis is longer than the device `max_texture_dimension_2d`.
    ///
    /// `Surface::configure` reports that size through the device error sink.
    /// Nothing here installs a handler, so the call is refused first. An axis
    /// equal to the limit is still accepted.
    #[error("a surface extent is longer than the device texture limit")]
    ExtentUnavailable,
    /// No reported format can be a render attachment.
    #[error("the surface reported no format that can be a render attachment")]
    NoRenderAttachment,
    /// The surface reported no present mode.
    #[error("the surface reported no present mode")]
    NoPresentMode,
    /// The surface reported no alpha mode.
    #[error("the surface reported no alpha mode")]
    NoAlphaMode,
    /// The viewport has no surface to reconfigure.
    #[error("this viewport has no surface")]
    NotAttached,
    /// The format the surface would use is not the format the graph was compiled for.
    ///
    /// Returned before `configure`, so the previous configuration stays.
    #[error("the surface format is not the format the graph was compiled for")]
    FormatDiffers,
}

/// Whether both axes fit in `max_texture_dimension_2d`.
///
/// An axis equal to the limit fits. A longer axis does not. Zero is not
/// decided here. The caller refuses an empty extent on its own.
fn surface_extent_fits(width: u32, height: u32, max_texture_dimension_2d: u32) -> bool {
    width <= max_texture_dimension_2d && height <= max_texture_dimension_2d
}

/// The first reported format whose usages include a render attachment.
///
/// The plan does not hard-code `Rgba8Unorm` or `Bgra8Unorm`. `formats` is the
/// order `Surface::get_capabilities` reported. `allowed` is what the adapter
/// says that format may be used for.
#[must_use]
pub fn first_render_attachment(
    formats: &[wgpu::TextureFormat],
    mut allowed: impl FnMut(wgpu::TextureFormat) -> wgpu::TextureUsages,
) -> Option<wgpu::TextureFormat> {
    formats
        .iter()
        .copied()
        .find(|format| allowed(*format).contains(wgpu::TextureUsages::RENDER_ATTACHMENT))
}

/// A device loss, as the callback recorded it.
///
/// HLD section 22: "**Device loss is a real state, not an error path.**" This
/// is that state's payload, and it exists so the state is OBSERVED rather than
/// inferred from a later call failing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceLoss {
    /// wgpu's reason. Exactly two variants in the pinned version.
    pub reason: DeviceLostReason,
    /// wgpu's diagnostic text. For a human, never matched on.
    pub message: String,
}

/// Whether the device behind a [`GpuContext`] is still usable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceState {
    /// No loss has been reported.
    Live,
    /// A loss was reported, with the reason and text the callback carried.
    Lost(DeviceLoss),
}

/// The graph resources a device rebuild restored, registered by F-038's
/// render graph at creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphResources {
    /// How many pipelines the graph had compiled and the rebuild restores.
    pub pipelines_restored: u32,
    /// The graph cache generation. One at creation, bumped by each rebuild.
    pub cache_generation: u64,
}

/// What a successful [`GpuContext::recover`] produced.
///
/// It carries `caps`, and from F-038 the graph resources a rebuild restored.
/// HLD section 22 says to "rebuild the device and all resources", and
/// `recover`'s signature does not change as those resources arrive, which is
/// why this is a struct and not a bare `Caps`. Carrying restored state ends
/// the `Copy` derive F-037 had, so it is `Clone`.
///
/// **`caps` cannot currently differ from the pre-loss `caps`, and an earlier
/// version of this comment claimed it could.** [`ResolvedAdapter::open`] copies
/// the `Caps` the tier resolved to, which is immutable on the retained
/// adapter, so a rebuild reports the same four values by construction. The
/// field is therefore a convenience and not a warning. Re-deriving limits from
/// the adapter on a rebuild would be a second place `Caps` is built, and the
/// tier must not be re-resolved at all, because HLD section 7 says it "resolves
/// once at startup". If a driver reset ever does change an adapter's limits
/// under a live session, closing that gap is a decision with its own design
/// plan rather than a field whose documentation promises something the code
/// does not do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovered {
    /// The capabilities the rebuilt device resolved to.
    pub caps: Caps,
    /// The graph resources the rebuild restored, when a graph registered
    /// them with [`GpuContext::register_graph_resources`].
    pub graph: Option<GraphResources>,
}

/// The slot a device's loss callback writes into.
///
/// `Arc<Mutex<_>>` rather than a borrow, because
/// `Device::set_device_lost_callback` takes `impl Fn(..) + Send + 'static` in
/// the pinned wgpu and therefore cannot borrow the `GpuContext` it belongs to.
type LossSlot = Arc<Mutex<Option<DeviceLoss>>>;

/// Identity of one renderer device generation, including across wgpu instances.
#[derive(Clone, Debug)]
pub struct DeviceIdentity(LossSlot);

impl DeviceIdentity {
    /// Check that a resource still belongs to this renderer device generation.
    #[must_use]
    pub fn belongs_to(&self, gpu: &GpuContext) -> bool {
        Arc::ptr_eq(&self.0, &gpu.lost)
    }
}

/// Record a loss into a slot, keeping the FIRST one reported.
///
/// **A function rather than the rule written at each of its two call sites.**
/// A later report about the same dead device would otherwise overwrite the
/// reason the recovery decision is made from. [`recovers_from`] reads that
/// reason, so an `Unknown` overwritten by a `Destroyed` turns a session that
/// should rebuild into one that refuses.
///
/// **On the pinned wgpu that second report cannot arrive, and this guard is
/// defence in depth rather than a live case.** `wgpu-core` 30.0.1 stores the
/// closure as `Mutex<Option<DeviceLostClosure>>` and `resource.rs:987` reads it
/// with `.lock().take()`, so it fires at most once per device, and the browser
/// backend hangs it off a `lost` promise that also settles once. Neither is a
/// documented contract of the `wgpu` facade, and `Device::set_device_lost_callback`
/// promises nothing about multiplicity, so the rule is kept and its real reason
/// is stated: it is the invariant `GpuContext::inject_loss` needs, because the
/// test seam and the callback must apply the same rule or the seam stops
/// standing in for the thing it replaces.
///
/// It exists as its own function because its two callers are the loss callback
/// in [`GpuContext::new`], which needs a real device to reach, and
/// `GpuContext::inject_loss`, which is test-only. Writing the rule twice would
/// put a second copy in the seam that exists to test the first, and writing it
/// once inside the callback would leave it reachable only by hardware.
/// `gpu::tests::the_first_loss_reported_is_the_one_kept` drives this, in the CI
/// floor, with no adapter.
fn record_loss(slot: &Mutex<Option<DeviceLoss>>, loss: DeviceLoss) {
    let mut held = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if held.is_none() {
        *held = Some(loss);
    }
}

/// The device, the queue and the capabilities they resolved to, owned together.
///
/// **There is deliberately no accessor that yields an owned `Device` or
/// `Queue`.** `device()` and `queue()` hand out shared borrows and nothing
/// else, and `crates/ocelli-compute/tests/ui/` asserts the absence as a
/// compile error.
///
/// **What that does and does not defend against, stated precisely, because
/// the obvious reading is too strong.** `wgpu::Device` is itself `Clone`,
/// measured below rather than assumed, and it is a refcounted handle, so
/// cloning one yields the SAME device. Section 31's concern is that "two
/// devices cannot share textures", and a second device only arrives from a
/// second `request_device`. That is what `ci/check-device-ownership.sh`
/// refuses, and it is the load-bearing guard.
///
/// This type is still not `Clone`, for the smaller and separate reason that
/// the device, the queue and the resolved `Caps` should have one owner. A
/// second owner is not a second device, it is a second place to look.
///
/// Nor does this type create anything. `new` takes a device and a queue that
/// already exist. Adapter enumeration and tier resolution are F-004's, in
/// `caps` and `probe`, and doing them here would be a second copy of a decision
/// this project wants exactly once. **F-037 added the loss state and the
/// rebuild**, which are about a device that already exists rather than about
/// which device to open, so they belong to the type that owns one.
#[derive(Debug)]
pub struct GpuContext {
    /// The instance the adapter was enumerated from. Surfaces are created
    /// from this value and from no other. It is a clone of the handle
    /// [`crate::probe::ResolvedAdapter`] retained, not a second instance.
    instance: wgpu::Instance,
    device: Device,
    queue: Queue,
    caps: Caps,
    /// Graph resources F-038 registered, carried across a rebuild.
    graph: Option<GraphResources>,
    /// Written by this device's loss callback and by nothing else.
    ///
    /// **One slot per device, created in `new` beside the callback that writes
    /// it.** That is what makes a loss reported after a rebuild land on the
    /// device it belongs to: the old device's callback holds an `Arc` to the
    /// OLD slot, which is dropped with the old context, so it cannot mark the
    /// new device lost.
    lost: LossSlot,
}

impl GpuContext {
    /// Capture this device generation for a resource prepared outside the renderer.
    #[must_use]
    pub fn device_identity(&self) -> DeviceIdentity {
        DeviceIdentity(Arc::clone(&self.lost))
    }

    /// Take ownership of an already-created device and queue, and start
    /// watching it for loss.
    ///
    /// This crate is the only one permitted to call `request_device`, so in
    /// practice the arguments come from within `ocelli-render`, today from
    /// [`ResolvedAdapter::open`]. The constructor is public because the
    /// oracle's software-adapter path in F-X002 needs to build one too.
    ///
    /// **Registering the loss callback is this constructor's job and not the
    /// caller's.** HLD section 22 makes device loss "a real state, not an error
    /// path", and a `GpuContext` whose device nobody is watching would answer
    /// [`GpuContext::state`] with `Live` for a device that is gone, which is a
    /// worse answer than no answer. Putting the registration here means there
    /// is no window in which a context exists and is unobserved, and no second
    /// constructor that forgets.
    #[must_use]
    pub fn new(instance: wgpu::Instance, device: Device, queue: Queue, caps: Caps) -> Self {
        let lost: LossSlot = Arc::new(Mutex::new(None));
        let sink = Arc::clone(&lost);
        device.set_device_lost_callback(move |reason, message| {
            record_loss(&sink, DeviceLoss { reason, message });
        });
        Self {
            instance,
            device,
            queue,
            caps,
            graph: None,
            lost,
        }
    }

    /// The instance this device was opened from.
    ///
    /// Crate-private. [`GpuContext::attach_target`] creates the product
    /// surface from this handle.
    pub(crate) fn instance(&self) -> &wgpu::Instance {
        &self.instance
    }

    /// Create a surface from the instance that produced this device.
    ///
    /// This is the product path. The WebGL tier probe creates a surface
    /// earlier, because WebGL2 `request_adapter` requires a compatible
    /// surface before a device exists, and this method is only reachable
    /// after [`crate::probe::ResolvedAdapter::open`]. The target is whatever
    /// the caller can turn into a [`wgpu::SurfaceTarget`]: an offscreen
    /// canvas on wasm, named in `ocelli-wasm`, or a window on a native entry
    /// point. A second instance is not constructed here.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::Create`] when wgpu refuses the target.
    pub fn attach_target<'window>(
        &self,
        target: impl Into<wgpu::SurfaceTarget<'window>>,
    ) -> Result<wgpu::Surface<'window>, SurfaceError> {
        self.instance
            .create_surface(target)
            .map_err(|error| SurfaceError::Create(error.to_string()))
    }

    /// Configure `surface` for `extent` and return the format it will draw.
    ///
    /// The format is the first one [`wgpu::Surface::get_capabilities`] reports
    /// that can be a render attachment. It is not a hard-coded
    /// `Rgba8Unorm` or `Bgra8Unorm`. Present mode and alpha mode are the first
    /// values the surface reports, for the same reason.
    ///
    /// # Errors
    ///
    /// [`SurfaceError::EmptyExtent`] when either axis is 0, because
    /// `Surface::configure` panics on an empty swap chain.
    /// [`SurfaceError::ExtentUnavailable`] when an axis is longer than the
    /// device `max_texture_dimension_2d`. An axis equal to that limit is
    /// accepted. The check uses `>` so the limit itself still configures.
    /// [`SurfaceError::NoRenderAttachment`] when no reported format can be
    /// drawn to. [`SurfaceError::NoPresentMode`] or
    /// [`SurfaceError::NoAlphaMode`] when the surface reports none.
    pub fn configure_viewport(
        &self,
        surface: &wgpu::Surface<'_>,
        adapter: &ResolvedAdapter,
        extent: (u32, u32),
    ) -> Result<wgpu::TextureFormat, SurfaceError> {
        self.configure_surface(surface, adapter, extent, None)
    }

    /// Configure the browser volume surface for already windowed display bytes.
    /// The worker copies those bytes into an sRGB canvas in the same task.
    ///
    /// # Errors
    ///
    /// A configuration error from [`Self::configure_viewport`], or
    /// [`SurfaceError::NoRenderAttachment`] if RGBA8 unorm is unavailable.
    pub fn configure_volume_surface(
        &self,
        surface: &wgpu::Surface<'_>,
        adapter: &ResolvedAdapter,
        extent: (u32, u32),
    ) -> Result<wgpu::TextureFormat, SurfaceError> {
        self.configure_surface(
            surface,
            adapter,
            extent,
            Some(wgpu::TextureFormat::Rgba8Unorm),
        )
    }

    fn configure_surface(
        &self,
        surface: &wgpu::Surface<'_>,
        adapter: &ResolvedAdapter,
        extent: (u32, u32),
        required: Option<wgpu::TextureFormat>,
    ) -> Result<wgpu::TextureFormat, SurfaceError> {
        let (width, height) = extent;
        if width == 0 || height == 0 {
            return Err(SurfaceError::EmptyExtent);
        }
        let max = self.device().limits().max_texture_dimension_2d;
        if !surface_extent_fits(width, height, max) {
            return Err(SurfaceError::ExtentUnavailable);
        }
        let capabilities = surface.get_capabilities(adapter.wgpu_adapter());
        let format = first_render_attachment(&capabilities.formats, |format| {
            if required.is_some_and(|required| format != required) {
                return wgpu::TextureUsages::empty();
            }
            adapter
                .wgpu_adapter()
                .get_texture_format_features(format)
                .allowed_usages
        })
        .ok_or(SurfaceError::NoRenderAttachment)?;
        let present_mode = capabilities
            .present_modes
            .first()
            .copied()
            .ok_or(SurfaceError::NoPresentMode)?;
        let alpha_mode = capabilities
            .alpha_modes
            .first()
            .copied()
            .ok_or(SurfaceError::NoAlphaMode)?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width,
            height,
            desired_maximum_frame_latency: 2,
            present_mode,
            alpha_mode,
            view_formats: Vec::new(),
        };
        surface.configure(self.device(), &config);
        Ok(format)
    }

    /// Register the graph resources a rebuild must restore.
    ///
    /// F-038's graph calls this at creation with the pipeline count it
    /// compiled. A rebuild returns the same count with the generation bumped,
    /// in [`Recovered`]. Calling it again replaces the count.
    pub fn register_graph_resources(&mut self, pipelines_restored: u32) {
        self.graph = Some(GraphResources {
            pipelines_restored,
            cache_generation: self.graph.map_or(1, |graph| graph.cache_generation),
        });
    }

    /// Whether this device is still usable, as OBSERVED rather than inferred.
    ///
    /// HLD section 22's "real state". The answer comes from the callback wgpu
    /// invoked, not from a later call having failed, because by the time a call
    /// fails the session has already tried to render with a dead device.
    #[must_use]
    pub fn state(&self) -> DeviceState {
        let slot = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        slot.clone().map_or(DeviceState::Live, DeviceState::Lost)
    }

    /// Rebuild the device and the queue on the same adapter.
    ///
    /// HLD section 22: "Handle device_lost, rebuild the device and all
    /// resources, and restore viewport state from the shell's copy." This does
    /// the first of those three, and from F-038 returns the registered graph
    /// resources in [`Recovered`] for the caller to reinstall. Viewport state
    /// itself stays with the shell copy and is re-supplied by the caller, so
    /// no viewport type is invented here ahead of E7.
    ///
    /// The adapter is the caller's, retained by [`crate::probe::resolve_adapter`],
    /// so a rebuild costs no second detection pass. Re-running detection here
    /// would also be wrong: HLD section 7 says the tier "resolves once at
    /// startup", and a session that silently changed tier mid-flight is the
    /// quietly-different-answer deviation D-07 refuses.
    ///
    /// # Errors
    ///
    /// [`DeviceError::NotLost`] when the device is live, because recovering a
    /// working device would discard it. [`DeviceError::Unrecoverable`] when
    /// [`crate::caps::recovers_from`] says no, which today is a deliberate
    /// `destroy`. [`DeviceError::Refused`] when the adapter refuses, in which
    /// case **this context is left in its `Lost` state rather than half
    /// rebuilt**, so a caller that retries sees the same loss it started from.
    pub async fn recover(&mut self, adapter: &ResolvedAdapter) -> Result<Recovered, DeviceError> {
        let loss = match self.state() {
            DeviceState::Live => return Err(DeviceError::NotLost),
            DeviceState::Lost(loss) => loss,
        };
        if !recovers_from(loss.reason) {
            return Err(DeviceError::Unrecoverable(loss.reason));
        }
        // Opened BEFORE anything here is replaced, so a refusal leaves the
        // context exactly as it was rather than half rebuilt.
        //
        // **THIS IS THE ONE PLACE TWO DEVICES BRIEFLY COEXIST**, and the
        // module header's claim about the probe is about the probe. Between
        // this line and the assignment below, the old device handle and the new
        // one are both alive. That is deliberate and is the cost of the
        // guarantee above: releasing the old one first would leave a caller
        // whose rebuild then failed with no device at all.
        //
        // HLD section 31's invariant is untouched, because its concern is
        // stated as "two devices cannot share textures, which would defeat the
        // entire point", and nothing shares anything across this line. The old
        // device is lost, by the check above, so it renders nothing. The
        // graph's pipelines were created on it and are not shared with the new
        // device. The registration copied below is the count and the
        // generation. The caller reinstalls the pipelines. The old device
        // handle is dropped at the assignment. `ci/check-device-ownership.sh`
        // is about who may CREATE a device and is unaffected.
        let rebuilt = adapter.open().await?;
        let caps = *rebuilt.caps();
        // The graph registration survives the rebuild with its generation
        // bumped, because the pipelines it counts are rebuilt on the new
        // device and are not the objects the old device owned.
        let mut graph = self.graph;
        if let Some(restored) = &mut graph {
            restored.cache_generation += 1;
        }
        // The whole context, so the old device, the old queue and the old loss
        // slot go together. A rebuild that kept the slot would start `Lost`.
        *self = rebuilt;
        self.graph = graph;
        Ok(Recovered { caps, graph })
    }

    /// The shared device. Borrowed, never handed over.
    #[must_use]
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// The shared queue. Borrowed, never handed over.
    ///
    /// Section 22 requires **one `queue.submit()` per frame** across all
    /// viewports. A borrow is what lets the render graph keep that promise,
    /// because nothing else can hold a queue to submit on its own.
    #[must_use]
    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The capabilities this device resolved to.
    #[must_use]
    pub fn caps(&self) -> &Caps {
        &self.caps
    }

    /// Whether a compute kernel may run on this context at all.
    ///
    /// Reads `Caps`, so a tier B or tier C context answers `false` and a
    /// kernel with no fallback reports its feature unavailable rather than
    /// quietly producing a different answer. Section 31, and deviation D-07's
    /// generalisation of it.
    ///
    /// **The decision is [`crate::caps::compute_available`] and this only
    /// forwards.**
    /// It was written out here, and `GpuContext::new` needs a real device, so
    /// the one decision in this module was reachable by no test in the CI
    /// floor: mutating its `&&` to `||` survived nine sprint-review passes.
    /// `lib.rs` already says where a decision belongs, "everything that can be
    /// WRONG about a tier is in `caps`, which needs no adapter to test", and
    /// the arithmetic being here contradicted it. A forwarder is normally a
    /// construct this repository refuses, and it is the right shape in this one
    /// case because the alternative is the decision existing twice.
    ///
    /// **The gap this paragraph used to record is CLOSED on a machine with an
    /// adapter, and still open on one without.** The decision has been tested
    /// exhaustively by `caps::tests` since it moved there. The forwarder was
    /// reachable by no test at all, because reaching it needs a `GpuContext`
    /// and `GpuContext::new` needs a real `Device`. Measured for the S03
    /// review's tenth pass: replacing the body with
    /// `!compute_available(&self.caps)` left `bin/ocelli.sh test ocelli-render`
    /// at exit 0, 63 passed and 0 failed.
    ///
    /// F-037 builds a `GpuContext` a test can construct, and
    /// `tests/device.rs::compute_availability_on_a_real_context_matches_the_decision`
    /// drives this forwarder against `compute_available` on a real device. That
    /// test is `#[ignore]`d, because deviation D-04 leaves the CI floor without
    /// an adapter, and `bin/ocelli.sh gate gpu` is what runs it, in the
    /// `--sprint` and `--all` profiles and never in CI.
    ///
    /// **So the honest statement is that the forwarder is watched by a gate
    /// that needs hardware, rather than by nothing.** On CI it remains
    /// unreached, and the human check `docs/hld/24-agent-code-standards.md`
    /// section 27.3 requires is still the last line of defence there. F-X002's
    /// software-adapter path is what would close it in CI, and it is S14.
    #[must_use]
    pub fn supports_compute(&self) -> bool {
        compute_available(&self.caps)
    }

    /// Write a loss record as if the callback had delivered it.
    ///
    /// **This exists because the recoverable arm of [`GpuContext::recover`] is
    /// otherwise reachable by nothing.** The pinned wgpu can be asked for
    /// exactly one loss, `Destroyed`, through `Device::destroy`, and that is
    /// the reason [`recovers_from`] refuses. `Unknown` is the reason this
    /// project rebuilds from and it arrives from a driver reset, a backgrounded
    /// tab or an OOM, none of which an API call produces. Without this seam,
    /// `*self = rebuilt` would be a line no test executes, which is the shape
    /// this crate has already been caught with twice.
    ///
    /// It is `pub(crate)` and `#[cfg(test)]`, so it is not a public test hook
    /// and cannot be reached from `tests/device.rs`. The recovery test that
    /// needs it lives in this module's own test submodule for that reason.
    ///
    /// **What it does NOT prove**, because a fabricated input is weaker than a
    /// real one: that a real driver reset produces `Unknown` and reaches this
    /// same slot. Nothing on one machine can prove that, and
    /// `docs/lld/gpu-ownership.md` records it as a known limit rather than as
    /// covered.
    /// It applies [`record_loss`], the same rule and the same code the callback
    /// applies, so the seam cannot diverge from the thing it stands in for.
    #[cfg(test)]
    pub(crate) fn inject_loss(&self, loss: DeviceLoss) {
        record_loss(&self.lost, loss);
    }
}

/// A command encoder borrowed for the duration of one dispatch.
///
/// This alias exists so `ocelli-compute` can name the encoder type in its
/// public signature without every caller importing `wgpu` directly. It is not
/// a wrapper and forwards nothing.
pub type SharedEncoder<'a> = &'a mut CommandEncoder;

#[cfg(test)]
mod tests {
    use super::first_render_attachment;

    /// The first reported format wins when it can be a render attachment.
    ///
    /// `Rgba8UnormSrgb` is neither of the two formats a hard-coded choice
    /// would name. A helper that returns `Rgba8Unorm` or `Bgra8Unorm` fails
    /// this row.
    #[test]
    fn the_first_renderable_format_is_not_a_hard_coded_choice() {
        let formats = [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Bgra8Unorm,
        ];
        let chosen = first_render_attachment(&formats, |_| wgpu::TextureUsages::RENDER_ATTACHMENT);
        assert_eq!(chosen, Some(wgpu::TextureFormat::Rgba8UnormSrgb));
    }

    /// A leading format that cannot be a render attachment is skipped.
    /// Taking `formats.first()` unconditionally would answer `R32Float`.
    #[test]
    fn a_format_that_cannot_be_attached_is_skipped() {
        let formats = [
            wgpu::TextureFormat::R32Float,
            wgpu::TextureFormat::Rgba8Unorm,
        ];
        let chosen = first_render_attachment(&formats, |format| {
            if format == wgpu::TextureFormat::Rgba8Unorm {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            } else {
                wgpu::TextureUsages::TEXTURE_BINDING
            }
        });
        assert_eq!(chosen, Some(wgpu::TextureFormat::Rgba8Unorm));
        assert_eq!(
            first_render_attachment(&[], |_| wgpu::TextureUsages::RENDER_ATTACHMENT),
            None
        );
    }

    /// `wgpu::Device` is `Clone`, and this project's contract has to be
    /// written knowing that.
    ///
    /// The claim is executable rather than folklore, which is the same reason
    /// F-001 asserted that `Transform::inverse` on a singular transform
    /// returns non-finite values instead of leaving it in a comment. If a
    /// future wgpu makes `Device` non-`Clone`, this goes red and the reasoning
    /// in `GpuContext`'s documentation gets revisited rather than silently
    /// becoming wrong.
    ///
    /// It does NOT mean a clone is a second device. `Device` is a refcounted
    /// handle, so a clone is the same device, and section 31's "two devices
    /// cannot share textures" is about a second `request_device`, which
    /// `ci/check-device-ownership.sh` refuses.
    #[test]
    fn wgpu_device_is_a_clonable_handle() {
        fn assert_clone<T: Clone>() {}
        assert_clone::<wgpu::Device>();
        assert_clone::<wgpu::Queue>();
    }

    /// 8192 equals the limit and is accepted. 8193 on either axis is not.
    #[test]
    fn an_extent_equal_to_the_texture_limit_fits_and_one_past_it_does_not() {
        assert!(super::surface_extent_fits(8192, 8192, 8192));
        assert!(super::surface_extent_fits(8192, 1, 8192));
        assert!(super::surface_extent_fits(1, 8192, 8192));
        assert!(!super::surface_extent_fits(8193, 1, 8192));
        assert!(!super::surface_extent_fits(1, 8193, 8192));
    }

    /// **The rebuild arm of `recover`, which nothing else reaches.**
    ///
    /// `Unknown` is the reason HLD section 22's population produces and the one
    /// [`crate::caps::recovers_from`] rebuilds from, and the pinned wgpu offers
    /// no way to ask for it. So the loss is injected through the same slot the
    /// callback writes, and what is proved is everything after the decision:
    /// the retained adapter opens a replacement, the context becomes the new
    /// device, the reported capabilities come back, and **the rebuilt context
    /// starts `Live` rather than inheriting the loss it was rebuilt from.**
    ///
    /// That last clause is the one that would otherwise rot. `recover` replaces
    /// the whole context, so the dead device's loss slot goes with it. A
    /// rebuild that kept the slot hands back something that reports `Lost` the
    /// instant it exists, and a caller driving recovery from `state()` would
    /// rebuild forever.
    ///
    /// In this module rather than in `tests/device.rs` because the injection
    /// seam is `pub(crate)`, and it is `pub(crate)` rather than public because
    /// a public way to tell a live device it is dead is not something this
    /// crate should offer.
    #[test]
    #[ignore = "needs a real GPU adapter, which the CI floor does not have (D-04)"]
    fn an_unknown_loss_is_rebuilt_and_the_new_context_is_live() {
        use crate::caps::{Tier, TierRequest};
        use crate::gpu::{DeviceLoss, DeviceState};
        use crate::probe::resolve_adapter;

        let start = std::time::Instant::now();
        let mut clock = || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
        let Some(adapter) = pollster::block_on(resolve_adapter(TierRequest::Auto, &mut clock))
        else {
            println!("this machine resolved tier C, so there is no device to rebuild");
            return;
        };
        assert_ne!(adapter.resolution().caps.tier, Tier::Cpu);

        // `assert!` then a refutable binding, which is this repository's shape
        // for a fallible value in a test. `unwrap`, `expect` and `panic!` are
        // all denied at the workspace, because HLD section 23 makes a panic
        // inside wasm a poisoned instance rather than an error path.
        let opened = pollster::block_on(adapter.open());
        assert!(opened.is_ok(), "an adapter resolved and no device opened");
        let Ok(mut context) = opened else { return };
        let caps_before = *context.caps();
        // A clone of the handle, kept so the rebuild can be proved to have
        // produced a DIFFERENT device. `wgpu::Device` is a refcounted handle
        // and `gpu::tests::wgpu_device_is_a_clonable_handle` asserts that, so
        // this is the same device rather than a second one.
        let device_before = context.device().clone();

        context.inject_loss(DeviceLoss {
            reason: wgpu::DeviceLostReason::Unknown,
            message: "injected, see this test's documentation".to_owned(),
        });
        assert!(
            matches!(context.state(), DeviceState::Lost(_)),
            "the injected loss did not reach the slot state() reads"
        );

        let outcome = pollster::block_on(context.recover(&adapter));
        assert!(
            outcome.is_ok(),
            "an Unknown loss was not rebuilt: {outcome:?}"
        );
        let Ok(recovered) = outcome else { return };

        // **THE DEVICE ACTUALLY CHANGED.** Without this row a `recover` that
        // kept the dead device and merely cleared the loss flag passes every
        // other assertion here: the caps match because they are copied from the
        // same `ResolvedAdapter`, the state is `Live` because the flag was
        // cleared, and the submission below succeeds because the old device was
        // never really destroyed in this test, only told it was lost. Measured
        // in the F-037 review's first pass, where that mutation was GREEN.
        assert_ne!(
            *context.device(),
            device_before,
            "recover cleared the loss flag and kept the dead device"
        );

        assert_eq!(recovered.caps, caps_before);
        assert_eq!(context.caps(), &caps_before);
        assert_eq!(
            context.state(),
            DeviceState::Live,
            "the rebuilt context inherited the loss it was rebuilt from"
        );

        // A working device, not merely a handle.
        let encoder = context
            .device()
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ocelli recovery probe"),
            });
        context.queue().submit(std::iter::once(encoder.finish()));
        assert!(context.device().poll(wgpu::PollType::Poll).is_ok());
    }

    /// **First loss wins, so a second report cannot rewrite the reason recovery
    /// decides on.**
    ///
    /// Driven through the injection seam, which applies the same rule the
    /// callback does. An `Unknown` overwritten by a `Destroyed` turns a session
    /// that should rebuild into one that refuses, and the two reports would
    /// both be about the same dead device.
    ///
    /// **It drives the production [`super::record_loss`]**, which is the same
    /// function and the same code the loss callback runs, rather than
    /// rebuilding the rule in the test body. A test that reimplements the rule
    /// it is checking asserts the arithmetic against itself and stays green
    /// when the production guard is deleted, which is the failure this crate
    /// has already recorded twice in `probe.rs`.
    ///
    /// It needs no adapter, because `record_loss` is about the slot rather than
    /// about a device, so it runs in the CI floor that deviation D-04 leaves
    /// without one. That is the whole reason the rule is a free function.
    #[test]
    fn the_first_loss_reported_is_the_one_kept() {
        use super::{DeviceLoss, record_loss};
        use std::sync::{Mutex, PoisonError};

        let slot: Mutex<Option<DeviceLoss>> = Mutex::new(None);
        record_loss(
            &slot,
            DeviceLoss {
                reason: wgpu::DeviceLostReason::Unknown,
                message: "first".to_owned(),
            },
        );
        record_loss(
            &slot,
            DeviceLoss {
                reason: wgpu::DeviceLostReason::Destroyed,
                message: "second".to_owned(),
            },
        );

        let held = slot.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(
            held.as_ref().map(|loss| loss.reason),
            Some(wgpu::DeviceLostReason::Unknown),
            "a later report overwrote the reason recovery decides on"
        );
        assert_eq!(
            held.as_ref().map(|loss| loss.message.as_str()),
            Some("first")
        );
    }

    /// An empty slot takes the first loss at all, which the test above assumes
    /// and does not assert on its own: a `record_loss` that never wrote
    /// anything satisfies neither, but one that wrote only when the slot was
    /// ALREADY full would satisfy the message assertion vacuously through
    /// `None`. Separated so each row fails for one reason.
    #[test]
    fn an_empty_slot_takes_the_loss_it_is_given() {
        use super::{DeviceLoss, record_loss};
        use std::sync::{Mutex, PoisonError};

        let slot: Mutex<Option<DeviceLoss>> = Mutex::new(None);
        record_loss(
            &slot,
            DeviceLoss {
                reason: wgpu::DeviceLostReason::Destroyed,
                message: "only".to_owned(),
            },
        );

        let held = slot.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(
            held.as_ref().map(|loss| loss.reason),
            Some(wgpu::DeviceLostReason::Destroyed)
        );
    }
}
