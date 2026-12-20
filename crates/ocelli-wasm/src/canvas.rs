//! Offscreen canvas attachment for one render worker.
//!
//! The browser type is named here and nowhere else. `ocelli-render` creates
//! the surface from the instance that produced the device. The decode-worker
//! build does not compile this module. The session type is `crate::session`.
//! One context serves every viewport in the table.

#[cfg(feature = "volume-worker")]
mod solid_retirement;

use std::cell::RefCell;

use js_sys::Reflect;
use js_sys::Uint8ClampedArray;
use ocelli_render::{
    GpuContext, RasterResult, RenderGraph, ResolvedAdapter, TierRequest, ViewportId, device_extent,
    resolve_adapter,
};
// D1, the lead ruling after slice C2b review pass 3: these two name the
// recovery accessors' types, which compile only beside the volume module.
// The default, video and mpeg2 builds compile this module without them, so
// an unguarded import is an unused-import warning there.
#[cfg(feature = "volume-worker")]
use ocelli_render::{DeviceState, Recovered};
// D1: the render worker's own stack path registers through this pass and
// these placeholder views, exactly as it did before the stored ruling.
#[cfg(not(feature = "volume-worker"))]
use ocelli_render::{BlendMode, Pass, StackPass, StoredRoute, VoiParams};
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;
use web_sys::ImageData;
use web_sys::OffscreenCanvas;
use web_sys::OffscreenCanvasRenderingContext2d;
#[cfg(feature = "volume-worker")]
use web_sys::WebGl2RenderingContext;

use crate::canvas_rejection::ResizeRejection;
use crate::session::bind::with_session;
use crate::surface_state::{SurfaceRow, SurfaceState};

/// Viewports one worker may attach. One context, not a pool.
const CAPACITY: usize = 8;

struct ViewportRow {
    id: ViewportId,
    /// The cell's slab row, registered at the cell's first slab request
    /// through `register_volume_slab_row`, F-253's second render row, AC15.
    /// `None` until then, and the reuse check the table itself holds: a
    /// row with an id registers nothing again.
    slab: Option<ViewportId>,
    ray: Option<RayRow>,
    solid: Option<ViewportId>,
    /// Which row owns the cell's one surface. Resizes target that row.
    active: SurfaceRow,
}

#[derive(Clone, Copy)]
struct RayRow {
    id: ViewportId,
    residency: ocelli_cache::VolumeId,
}

impl ViewportRow {
    fn state(&self) -> SurfaceState {
        SurfaceState::with_rows(self.active, self.slab.is_some(), self.ray.is_some())
            .with_solid_row(self.solid.is_some())
    }

    fn row(&self, kind: SurfaceRow) -> Option<ViewportId> {
        match kind {
            SurfaceRow::Plane => Some(self.id),
            SurfaceRow::Slab => self.slab,
            SurfaceRow::Ray => self.ray.map(|ray| ray.id),
            SurfaceRow::Solid => self.solid,
        }
    }
}

struct Table {
    opening: bool,
    unavailable: bool,
    adapter: Option<ResolvedAdapter>,
    context: Option<GpuContext>,
    graph: Option<RenderGraph>,
    /// The tier from `resolve` when no adapter is retained. An opened adapter
    /// wins over this, so a later device does not keep a stale label.
    tier: Option<&'static str>,
    rows: Vec<Option<ViewportRow>>,
    #[cfg(feature = "volume-worker")]
    webgl: Option<WebGlVolume>,
    #[cfg(feature = "volume-worker")]
    solid_retirement: solid_retirement::SolidRetirement,
}

impl Table {
    fn new() -> Self {
        let mut rows = Vec::new();
        rows.resize_with(CAPACITY, || None);
        Self {
            opening: false,
            unavailable: false,
            adapter: None,
            context: None,
            graph: None,
            tier: None,
            rows,
            #[cfg(feature = "volume-worker")]
            webgl: None,
            #[cfg(feature = "volume-worker")]
            solid_retirement: solid_retirement::SolidRetirement::default(),
        }
    }
}

#[cfg(feature = "volume-worker")]
struct WebGlVolume {
    // wgpu's WebGL adapter accepts surfaces from the GL context it was
    // resolved against. Keep the probe canvas as the private source.
    source: OffscreenCanvas,
    context: WebGl2RenderingContext,
    cells: [Option<(OffscreenCanvas, OffscreenCanvasRenderingContext2d)>; CAPACITY],
}

#[cfg(feature = "volume-worker")]
impl WebGlVolume {
    fn new(source: OffscreenCanvas) -> Option<Self> {
        let context = source.get_context("webgl2").ok()??.dyn_into().ok()?;
        Some(Self {
            source,
            context,
            cells: std::array::from_fn(|_| None),
        })
    }

    fn require_live(&self) -> Result<(), crate::volume::VolumeRefusal> {
        // The pinned GLES backend can acquire a swapchain wrapper after
        // browser context loss without reporting wgpu device loss.
        if self.context.is_context_lost() {
            return Err(crate::volume::VolumeRefusal::Graph(
                "the volume WebGL2 context is lost".to_owned(),
            ));
        }
        Ok(())
    }

    fn make_cell(
        canvas: OffscreenCanvas,
    ) -> Result<(OffscreenCanvas, OffscreenCanvasRenderingContext2d), String> {
        let context: OffscreenCanvasRenderingContext2d = canvas
            .get_context("2d")
            .map_err(js_error)?
            .ok_or_else(|| "the volume canvas has no 2d context".to_owned())?
            .dyn_into()
            .map_err(|_| "the volume canvas context is not 2d".to_owned())?;
        context
            .set_global_composite_operation("copy")
            .map_err(js_error)?;
        Ok((canvas, context))
    }

    fn publish(
        &self,
        graph: &mut RenderGraph,
        target: usize,
        publication: SurfacePublication,
    ) -> Result<(), crate::volume::VolumeRefusal> {
        let result = self.copy_frame(graph, target, publication);
        if result.is_err() {
            graph.retry_volume_publication();
        }
        result
    }

    fn copy_frame(
        &self,
        graph: &mut RenderGraph,
        target: usize,
        publication: SurfacePublication,
    ) -> Result<(), crate::volume::VolumeRefusal> {
        self.require_live()?;
        let addressed = !matches!(publication, SurfacePublication::Ordinary);
        // Both addressed operations commit the target last. A fractional
        // draw leaves a refused peer eligible for retry, while an appearance
        // edit keeps the last target bitmap until the peer copies succeed.
        for (cell, destination) in self.cells.iter().enumerate() {
            if addressed && cell == target {
                continue;
            }
            let (Some((canvas, context)), Some(rect)) =
                (destination, graph.volume_cell_frame(cell))
            else {
                continue;
            };
            if let Err(error) = Self::copy_cell(&self.source, canvas, context, rect, true) {
                if !matches!(publication, SurfacePublication::Fractional) {
                    return Err(error);
                }
                graph.retry_volume_publication();
            }
        }
        if addressed {
            let (Some((canvas, context)), Some(rect)) = (
                self.cells.get(target).and_then(Option::as_ref),
                graph.volume_cell_frame(target),
            ) else {
                return match publication {
                    SurfacePublication::RayAppearance => {
                        Err(crate::volume::VolumeRefusal::RayNotPresented)
                    }
                    _ => Ok(()),
                };
            };
            let resize = matches!(publication, SurfacePublication::Fractional);
            Self::copy_cell(&self.source, canvas, context, rect, resize)?;
        }
        Ok(())
    }

    fn copy_cell(
        source: &OffscreenCanvas,
        canvas: &OffscreenCanvas,
        context: &OffscreenCanvasRenderingContext2d,
        [x, y, width, height]: [u32; 4],
        resize: bool,
    ) -> Result<(), crate::volume::VolumeRefusal> {
        let publication_error = |error| crate::volume::VolumeRefusal::Graph(js_error(error));
        if canvas.width() != width || canvas.height() != height {
            if !resize {
                return Err(crate::volume::VolumeRefusal::RayNotPresented);
            }
            canvas.set_width(width);
            canvas.set_height(height);
            // Resizing resets the owned 2D context's drawing state.
            context
                .set_global_composite_operation("copy")
                .map_err(publication_error)?;
        }
        let (width, height) = (f64::from(width), f64::from(height));
        context
            .draw_image_with_offscreen_canvas_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                source,
                f64::from(x),
                f64::from(y),
                width,
                height,
                0.0,
                0.0,
                width,
                height,
            )
            .map_err(publication_error)
    }
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::new(Table::new());
}

enum OpenPhase {
    Ready,
    Unavailable,
    Open,
}

/// Attach `canvas` to `viewport` and size its bitmap from the CSS box.
///
/// The bitmap is set from [`device_extent`] before any device work, so a
/// later refusal still leaves the dimensions the caller can read. Tier C
/// sets that bitmap and does not attach a surface.
#[wasm_bindgen(js_name = attachOffscreenCanvas)]
pub async fn attach_offscreen_canvas(
    viewport: u32,
    canvas: OffscreenCanvas,
    css_width: f64,
    css_height: f64,
    dpr: f64,
) -> Result<(), String> {
    let extent = sized(&canvas, css_width, css_height, dpr).map_err(|error| error.to_string())?;
    let index = row_index(viewport).map_err(|error| error.to_string())?;
    ensure_device().await?;
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err("viewport table is busy".to_owned());
        };
        attach_bound(&mut table, index, canvas, extent)
    })
}

/// Resize a viewport that was attached, using the same four numbers.
///
/// The bitmap is updated even when no surface is bound. A bound surface is
/// reconfigured. Stored-sample uploads are not counted again. The typed
/// rejection is [`crate::canvas_rejection::ResizeRejection`], named beside
/// this module in name only so the volume module's host map test pins the
/// same type the glue maps.
#[wasm_bindgen(js_name = resizeOffscreenCanvas)]
pub fn resize_offscreen_canvas(
    viewport: u32,
    canvas: OffscreenCanvas,
    css_width: f64,
    css_height: f64,
    dpr: f64,
) -> Result<(), String> {
    resize_offscreen_canvas_checked(viewport, &canvas, css_width, css_height, dpr)
        .map_err(|error| error.to_string())
}

/// The typed resize path the export and the volume route's glue share, one
/// implementation and two mappers, so the page's text and the worker's
/// refusal name cannot disagree about what happened.
pub(crate) fn resize_offscreen_canvas_checked(
    viewport: u32,
    canvas: &OffscreenCanvas,
    css_width: f64,
    css_height: f64,
    dpr: f64,
) -> Result<(), ResizeRejection> {
    let extent = device_extent(css_width, css_height, dpr).map_err(ResizeRejection::Extent)?;
    let index = row_index(viewport)?;
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(ResizeRejection::TableBusy);
        };
        #[cfg(feature = "volume-worker")]
        if table.webgl.is_some() {
            return resize_bound(&mut table, index, extent);
        }
        resize_bound(&mut table, index, extent)?;
        if canvas.width() != extent.0 || canvas.height() != extent.1 {
            canvas.set_width(extent.0);
            canvas.set_height(extent.1);
        }
        Ok(())
    })
}

fn resize_bound(
    table: &mut Table,
    index: usize,
    extent: (u32, u32),
) -> Result<(), ResizeRejection> {
    if table.unavailable || table.context.is_none() {
        return Err(ResizeRejection::TierCNoDevice);
    }
    // F-253: the resize reconfigures the surface on the row that holds it,
    // a slab cell's slab row from the slab draw's move until the plane
    // draw's move back, the plane row otherwise. The row is the host state
    // machine's `holds` answer, the glue applying it.
    let id = table
        .rows
        .get(index)
        .and_then(Option::as_ref)
        .and_then(|row| row.row(row.state().holds()))
        .ok_or(ResizeRejection::NoSurface)?;
    let Table {
        context,
        adapter,
        graph,
        ..
    } = table;
    let (Some(context), Some(adapter), Some(graph)) =
        (context.as_ref(), adapter.as_ref(), graph.as_mut())
    else {
        return Err(ResizeRejection::TierCNoDevice);
    };
    graph
        .reconfigure_surface(context, adapter, id, extent)
        .map_err(ResizeRejection::Surface)
}

fn sized(
    canvas: &OffscreenCanvas,
    css_width: f64,
    css_height: f64,
    dpr: f64,
) -> Result<(u32, u32), ResizeRejection> {
    let extent = device_extent(css_width, css_height, dpr).map_err(ResizeRejection::Extent)?;
    canvas.set_width(extent.0);
    canvas.set_height(extent.1);
    Ok(extent)
}

fn row_index(viewport: u32) -> Result<usize, ResizeRejection> {
    let index = usize::try_from(viewport).unwrap_or(usize::MAX);
    if index >= CAPACITY {
        Err(ResizeRejection::ViewportRange)
    } else {
        Ok(index)
    }
}

// F-203 slice C2b. The volume module's plane draw and recovery driver read
// the private table through these accessors and nothing else. They
// compile only beside the volume module, so the render module gains no
// unused surface and the canvas table stays private to its own worker.

/// The device state the volume worker's recovery decision reads, AC22. A
/// table with no device is live, because a device that was never opened
/// has lost nothing.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_device_state() -> DeviceState {
    TABLE.with(|table| {
        table
            .try_borrow()
            .ok()
            .and_then(|table| table.context.as_ref().map(|context| context.state()))
            .unwrap_or(DeviceState::Live)
    })
}

/// Run `body` with the graph, the context, the adapter and the viewport id
/// of one bound row, the volume draw path's one accessor on the private
/// table.
///
/// The body answers in the volume module's own refusal vocabulary, review
/// D4: a named ortho refusal keeps its own code on the ring instead of
/// flattening to `Graph`, so the closure's error is the volume module's
/// [`VolumeRefusal`] and the table's own errors become `Graph` with their
/// text, the flattening they always were.
///
/// # Errors
///
/// The table is busy, no device is open, or the viewport has no row, each
/// a [`VolumeRefusal::Graph`], or the body's own refusal.
#[cfg(feature = "volume-worker")]
pub(crate) fn with_volume_graph<R>(
    viewport: u32,
    body: impl FnOnce(
        &mut RenderGraph,
        &GpuContext,
        &ResolvedAdapter,
        ViewportId,
    ) -> Result<R, crate::volume::VolumeRefusal>,
) -> Result<R, crate::volume::VolumeRefusal> {
    with_volume_graph_publication(viewport, false, body)
}

/// Allow an addressed fractional draw to publish independently of peer copies.
#[cfg(feature = "volume-worker")]
pub(crate) fn with_volume_graph_publication<R>(
    viewport: u32,
    own_publication: bool,
    body: impl FnOnce(
        &mut RenderGraph,
        &GpuContext,
        &ResolvedAdapter,
        ViewportId,
    ) -> Result<R, crate::volume::VolumeRefusal>,
) -> Result<R, crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "viewport table is busy".to_owned(),
            ));
        };
        let index = row_index(viewport)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        let Table {
            context,
            adapter,
            graph,
            rows,
            webgl,
            ..
        } = &mut *table;
        let id = rows
            .get(index)
            .and_then(Option::as_ref)
            .map(|row| row.id)
            .ok_or_else(|| {
                crate::volume::VolumeRefusal::Graph("this viewport has no surface".to_owned())
            })?;
        let (Some(context), Some(adapter), Some(graph)) =
            (context.as_ref(), adapter.as_ref(), graph.as_mut())
        else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "no device is open".to_owned(),
            ));
        };
        let before = graph.submissions();
        let result = body(graph, context, adapter, id);
        if let Some(webgl) = webgl
            && graph.submissions() != before
        {
            let publication = if own_publication {
                SurfacePublication::Fractional
            } else {
                SurfacePublication::Ordinary
            };
            webgl.publish(graph, index, publication)?;
        }
        result
    })
}

#[cfg(feature = "volume-worker")]
#[derive(Clone, Copy)]
pub(crate) enum SurfacePublication {
    Ordinary,
    Fractional,
    RayAppearance,
}

/// Run `body` with the graph, the context, the adapter, the id of the row
/// that holds the cell's one surface, and the host state machine's state
/// for the cell, the window change's and the resize tick's accessor: a
/// slab cell's surface is on its slab row from the slab draw's move until
/// the plane draw's move back, and the uniform update and the tick must
/// reach the row the surface shows. The state rides so a caller that
/// needs the machine's answer beyond the target row, the window change's
/// stale mark, D1's lead ruling after slice 4 review pass 1, asks the
/// machine rather than reading the table twice.
///
/// # Errors
///
/// The table is busy, no device is open, or the viewport has no row, each
/// a [`VolumeRefusal::Graph`], or the body's own refusal.
#[cfg(feature = "volume-worker")]
pub(crate) fn with_volume_surface_row<R>(
    viewport: u32,
    publication: SurfacePublication,
    body: impl FnOnce(
        &mut RenderGraph,
        &GpuContext,
        &ResolvedAdapter,
        ViewportId,
        SurfaceState,
    ) -> Result<R, crate::volume::VolumeRefusal>,
) -> Result<R, crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "viewport table is busy".to_owned(),
            ));
        };
        let index = row_index(viewport)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        let Table {
            context,
            adapter,
            graph,
            rows,
            webgl,
            ..
        } = &mut *table;
        let row = rows.get(index).and_then(Option::as_ref).ok_or_else(|| {
            crate::volume::VolumeRefusal::Graph("this viewport has no surface".to_owned())
        })?;
        // The surface row is the host state machine's `holds` answer, the
        // glue applying it: a window change on a slab cell reaches the
        // slab row, a plane cell's its plane row.
        let state = row.state();
        let id = row.row(state.holds());
        let id = id.ok_or_else(|| {
            crate::volume::VolumeRefusal::Graph("the cell's surface names no row".to_owned())
        })?;
        let (Some(context), Some(adapter), Some(graph)) =
            (context.as_ref(), adapter.as_ref(), graph.as_mut())
        else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "no device is open".to_owned(),
            ));
        };
        if let Some(webgl) = webgl.as_ref() {
            webgl.require_live()?;
        }
        let before = graph.submissions();
        let result = body(graph, context, adapter, id, state);
        if let Some(webgl) = webgl
            && graph.submissions() != before
        {
            if matches!(publication, SurfacePublication::RayAppearance) && result.is_err() {
                graph.retry_volume_publication();
            } else {
                webgl.publish(graph, index, publication)?;
            }
        }
        result
    })
}

/// Run `body` with the graph, the context, the adapter and the cell's slab
/// row id, the slab draw's and the blend change's accessor. The row must
/// exist, the first slab request having registered it through
/// [`volume_slab_row`], so a call before any slab request is a graph
/// refusal, not a registration.
///
/// # Errors
///
/// The table is busy, no device is open, the viewport has no row, or the
/// cell holds no slab row, each a [`VolumeRefusal::Graph`], or the body's
/// own refusal.
#[cfg(feature = "volume-worker")]
pub(crate) fn with_volume_slab_row<R>(
    viewport: u32,
    body: impl FnOnce(
        &mut RenderGraph,
        &GpuContext,
        &ResolvedAdapter,
        ViewportId,
    ) -> Result<R, crate::volume::VolumeRefusal>,
) -> Result<R, crate::volume::VolumeRefusal> {
    with_volume_named_row(viewport, SurfaceRow::Slab, body)
}

/// Run graph work for a cell's registered alternate row.
#[cfg(feature = "volume-worker")]
pub(crate) fn with_volume_named_row<R>(
    viewport: u32,
    kind: SurfaceRow,
    body: impl FnOnce(
        &mut RenderGraph,
        &GpuContext,
        &ResolvedAdapter,
        ViewportId,
    ) -> Result<R, crate::volume::VolumeRefusal>,
) -> Result<R, crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "viewport table is busy".to_owned(),
            ));
        };
        let index = row_index(viewport)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        let Table {
            context,
            adapter,
            graph,
            rows,
            webgl,
            ..
        } = &mut *table;
        let id = rows
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|row| row.row(kind))
            .ok_or_else(|| {
                crate::volume::VolumeRefusal::Graph(
                    "this cell has no requested render row".to_owned(),
                )
            })?;
        let (Some(context), Some(adapter), Some(graph)) =
            (context.as_ref(), adapter.as_ref(), graph.as_mut())
        else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "no device is open".to_owned(),
            ));
        };
        let before = graph.submissions();
        let result = body(graph, context, adapter, id);
        if let Some(webgl) = webgl
            && graph.submissions() != before
        {
            webgl.publish(graph, index, SurfacePublication::Ordinary)?;
        }
        result
    })
}

/// Register a bound-volume candidate row without moving the visible surface.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_register_ray_row(
    viewport: u32,
    residency: ocelli_cache::VolumeId,
    pass: ocelli_render::VolumePass,
    route: ocelli_render::StoredRoute,
) -> Result<(), crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| crate::volume::VolumeRefusal::TableBusy)?;
        let index = row_index(viewport).map_err(crate::volume::graph_refusal)?;
        let Table {
            rows,
            context,
            graph,
            ..
        } = &mut *table;
        let row = rows
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(crate::volume::VolumeRefusal::NoCell)?;
        if row.ray.is_some() {
            return Ok(());
        }
        let (Some(ctx), Some(graph)) = (context.as_ref(), graph.as_mut()) else {
            return Err(crate::volume::VolumeRefusal::TierCUnavailable);
        };
        let target = crate::volume::placeholder_target(ctx.device(), graph.color_format());
        let source = crate::volume::placeholder_source(ctx.device());
        let id = graph
            .register(
                ctx,
                target,
                source,
                ocelli_render::Pass::VolumeRaycast(pass),
                route,
            )
            .map_err(|error| match error {
                ocelli_render::GraphError::CapacityExhausted => {
                    crate::volume::VolumeRefusal::RayCapacity
                }
                error => crate::volume::graph_refusal(error),
            })?;
        row.ray = Some(RayRow { id, residency });
        Ok(())
    })
}

/// Drop the ray row after moving a visible ray back to its plane row.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_release_ray_row(viewport: u32) -> Result<(), crate::volume::VolumeRefusal> {
    remove_ray_row(viewport, true)
}

/// F-120. Drop the ray row while a ray frame is still finishing its rows.
///
/// The row's textures stay for the frame's `settle_ray_bricks` sweep, so
/// another row of the same residency that is refused later in the frame
/// restores from textures that still exist.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_drop_ray_row_in_frame(
    viewport: u32,
) -> Result<(), crate::volume::VolumeRefusal> {
    remove_ray_row(viewport, false)
}

#[cfg(feature = "volume-worker")]
fn remove_ray_row(viewport: u32, release: bool) -> Result<(), crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| crate::volume::VolumeRefusal::TableBusy)?;
        let index = row_index(viewport).map_err(crate::volume::graph_refusal)?;
        let Table { rows, graph, .. } = &mut *table;
        let Some(row) = rows.get_mut(index).and_then(Option::as_mut) else {
            return Ok(());
        };
        let Some(ray) = row.ray else { return Ok(()) };
        let graph = graph
            .as_mut()
            .ok_or(crate::volume::VolumeRefusal::DeviceLost)?;
        if row.active == SurfaceRow::Ray {
            graph
                .move_surface(ray.id, row.id)
                .map_err(crate::volume::graph_refusal)?;
            row.active = SurfaceRow::Plane;
        }
        graph.remove(ray.id).map_err(crate::volume::graph_refusal)?;
        if release {
            graph.release_unused_volume_ray_bricks(ray.residency);
        }
        row.ray = None;
        Ok(())
    })
}

/// Count active and queue-owned solid memory before a shared overlay admission.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_solid_gpu_bytes() -> Result<usize, crate::volume::VolumeRefusal> {
    use crate::volume::VolumeRefusal;
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| VolumeRefusal::TableBusy)?;
        let Table {
            graph,
            context,
            webgl,
            solid_retirement,
            ..
        } = &mut *table;
        let Some(graph) = graph else { return Ok(0) };
        solid_retirement.observe_submission(graph.submissions())?;
        if let Some(context) = context {
            solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
        }
        graph
            .volume_solid_active_bytes()
            .and_then(|active| active.checked_add(solid_retirement.bytes().ok()?))
            .ok_or(VolumeRefusal::SegBudget)
    })
}

#[cfg(feature = "volume-worker")]
fn retire_solid_row(
    graph: &mut RenderGraph,
    retirement: &mut solid_retirement::SolidRetirement,
    row: ViewportId,
) -> Result<(), crate::volume::VolumeRefusal> {
    use crate::volume::{VolumeRefusal, graph_refusal};
    // Confirm the row exists before moving its charge. Graph removal has
    // no other refusal and drops the CPU descriptors with the slot.
    graph.dirty(row).map_err(graph_refusal)?;
    retirement.observe_submission(graph.submissions())?;
    let (placeholder, _) = graph
        .solid_surface_placeholder_cost()
        .ok_or(VolumeRefusal::SegBudget)?;
    let (mesh, _) = graph.solid_surface_queue_bytes(row).unwrap_or_default();
    let bytes = placeholder
        .checked_add(mesh)
        .ok_or(VolumeRefusal::SegBudget)?;
    retirement.retire(bytes, retirement.has_pending_writes())?;
    graph.remove(row).map_err(graph_refusal)
}

#[cfg(feature = "volume-worker")]
fn solid_camera_allowance(
    graph: &RenderGraph,
    row: ViewportId,
    available: usize,
) -> Result<(usize, usize), crate::volume::VolumeRefusal> {
    use crate::volume::VolumeRefusal;
    let write = graph
        .solid_surface_camera_upload_bytes(row)
        .ok_or(VolumeRefusal::SegSurface)?;
    // A rejected presentation can queue a second write before the first
    // one has completed. Reserve both, without retaining unused capacity.
    let remaining = write
        .checked_mul(2)
        .and_then(|both| available.checked_sub(both))
        .ok_or(VolumeRefusal::SegBudget)?;
    Ok((write, remaining))
}

/// Stage a solid candidate with a temporary row. The previous row and
/// its GPU allocations remain available until the canvas publication lands.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_publish_solid_surface(
    viewport: u32,
    camera: &ocelli_render::SolidSurfaceCamera,
    meshes: &[ocelli_render::SolidSurfaceMesh<'_>],
    available: usize,
) -> Result<usize, crate::volume::VolumeRefusal> {
    use crate::volume::{VolumeRefusal, graph_refusal};
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| VolumeRefusal::TableBusy)?;
        let index = row_index(viewport).map_err(graph_refusal)?;
        let Table {
            rows,
            graph,
            context,
            webgl,
            solid_retirement,
            ..
        } = &mut *table;
        let (Some(graph), Some(context)) = (graph.as_mut(), context.as_ref()) else {
            return Err(VolumeRefusal::TierCUnavailable);
        };
        solid_retirement.observe_submission(graph.submissions())?;
        let (placeholder, initialization) = graph
            .solid_surface_placeholder_cost()
            .ok_or(VolumeRefusal::SegBudget)?;
        let mesh_available = available
            .checked_sub(placeholder)
            .and_then(|left| left.checked_sub(initialization))
            .ok_or(VolumeRefusal::SegBudget)?;
        // Registration initializes an all-present unit mask through the
        // shared row-aligned CPU write helper before staging the mesh.
        if mesh_available < wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize {
            return Err(VolumeRefusal::SegBudget);
        }
        let row = rows
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(VolumeRefusal::NoCell)?;
        let prior = row.row(row.active).ok_or(VolumeRefusal::NoCell)?;
        let prepared = graph
            .prepare_volume_solid(context, prior, camera, meshes, mesh_available)
            .map_err(|error| match error {
                ocelli_render::GraphError::SolidSurface(
                    ocelli_render::SolidSurfaceError::Budget,
                ) => VolumeRefusal::SegBudget,
                _ => graph_refusal(error),
            })?;
        let (device_bytes, uploads) = prepared.queue_bytes();
        solid_retirement.add_upload(uploads)?;
        let registered = graph.register(
            context,
            crate::volume::placeholder_target(context.device(), graph.color_format()),
            crate::volume::placeholder_source(context.device()),
            ocelli_render::Pass::SolidSurface,
            ocelli_render::StoredRoute::PreApplied,
        );
        let candidate = match registered {
            Ok(candidate) => candidate,
            Err(error) => {
                solid_retirement.retire(device_bytes, true)?;
                return Err(graph_refusal(error));
            }
        };
        solid_retirement.add_upload(initialization)?;
        if let Err(error) = graph.install_volume_solid(candidate, prepared) {
            solid_retirement.retire(device_bytes, true)?;
            retire_solid_row(graph, solid_retirement, candidate)?;
            return Err(graph_refusal(error));
        }
        if let Err(error) = graph.move_surface(prior, candidate) {
            retire_solid_row(graph, solid_retirement, candidate)?;
            solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
            return Err(graph_refusal(error));
        }
        let mut drew_candidate = false;
        let outcome = (|| {
            if !matches!(
                graph.tick(context),
                ocelli_render::FrameOutcome::Submitted { .. }
            ) || graph.dirty(candidate).map_err(graph_refusal)?.any()
            {
                return Err(VolumeRefusal::SegSurface);
            }
            drew_candidate = true;
            if let Some(webgl) = webgl.as_mut() {
                webgl.publish(graph, index, SurfacePublication::Ordinary)?;
            }
            Ok(())
        })();
        if let Err(error) = outcome {
            if graph.move_surface(candidate, prior).is_ok()
                && drew_candidate
                && matches!(
                    graph.tick(context),
                    ocelli_render::FrameOutcome::Submitted { .. }
                )
                && let Some(webgl) = webgl.as_mut()
            {
                let _ = webgl.publish(graph, index, SurfacePublication::Ordinary);
            }
            retire_solid_row(graph, solid_retirement, candidate)?;
            solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
            return Err(error);
        }
        let old = row.solid.replace(candidate);
        let state = row.state();
        row.active = state.after_move(state.move_to(SurfaceRow::Solid)).holds();
        if let Some(old) = old {
            retire_solid_row(graph, solid_retirement, old)?;
        }
        solid_retirement.observe_submission(graph.submissions())?;
        solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
        graph
            .solid_surface_bytes(candidate)
            .ok_or(VolumeRefusal::SegSurface)
    })
}

/// Submit one camera update on the existing row and restore the prior
/// uniform and bitmap if physical publication fails.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_move_solid_camera(
    viewport: u32,
    camera: &ocelli_render::SolidSurfaceCamera,
    previous: &ocelli_render::SolidSurfaceCamera,
    available: usize,
) -> Result<(), crate::volume::VolumeRefusal> {
    use crate::volume::{VolumeRefusal, graph_refusal};
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| VolumeRefusal::TableBusy)?;
        let Table {
            rows,
            graph,
            context,
            webgl,
            solid_retirement,
            ..
        } = &mut *table;
        let (Some(graph), Some(context)) = (graph.as_mut(), context.as_ref()) else {
            return Err(VolumeRefusal::TierCUnavailable);
        };
        let index = row_index(viewport).map_err(graph_refusal)?;
        let row = rows
            .get(index)
            .and_then(Option::as_ref)
            .filter(|row| row.active == SurfaceRow::Solid)
            .and_then(|row| row.solid)
            .ok_or(VolumeRefusal::SegMode)?;
        solid_retirement.observe_submission(graph.submissions())?;
        if camera == previous {
            let outcome = if graph.dirty(row).map_err(graph_refusal)?.any() {
                present_solid(graph, context, webgl, row, index)
            } else {
                Ok(())
            };
            solid_retirement.observe_submission(graph.submissions())?;
            solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
            return outcome;
        }
        let (write, _) = solid_camera_allowance(graph, row, available)?;
        graph
            .set_solid_surface_camera(context, row, camera)
            .map_err(graph_refusal)?;
        solid_retirement.add_upload(write)?;
        let outcome = present_solid(graph, context, webgl, row, index);
        solid_retirement.observe_submission(graph.submissions())?;
        if outcome.is_err()
            && graph
                .set_solid_surface_camera(context, row, previous)
                .is_ok()
        {
            solid_retirement.add_upload(write)?;
            let _ = present_solid(graph, context, webgl, row, index);
        }
        solid_retirement.observe_submission(graph.submissions())?;
        solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
        outcome
    })
}

#[cfg(feature = "volume-worker")]
fn present_solid(
    graph: &mut ocelli_render::RenderGraph,
    context: &ocelli_render::GpuContext,
    webgl: &mut Option<WebGlVolume>,
    row: ocelli_render::ViewportId,
    index: usize,
) -> Result<(), crate::volume::VolumeRefusal> {
    use crate::volume::{VolumeRefusal, graph_refusal};
    let outcome = graph.tick(context);
    if outcome == ocelli_render::FrameOutcome::DeviceLost {
        return Err(VolumeRefusal::DeviceLost);
    }
    if !matches!(outcome, ocelli_render::FrameOutcome::Submitted { .. })
        || graph.dirty(row).map_err(graph_refusal)?.any()
    {
        return Err(VolumeRefusal::SegSurface);
    }
    if let Some(webgl) = webgl.as_mut() {
        webgl.publish(graph, index, SurfacePublication::Ordinary)?;
    }
    Ok(())
}

/// Resize only the depth attachment and surface, retaining the mesh and
/// the old attachment until the new bitmap is published.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_resize_solid(
    viewport: u32,
    canvas: &OffscreenCanvas,
    camera: &ocelli_render::SolidSurfaceCamera,
    previous: &ocelli_render::SolidSurfaceCamera,
    available: usize,
) -> Result<usize, crate::volume::VolumeRefusal> {
    use crate::volume::{VolumeRefusal, graph_refusal};
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| VolumeRefusal::TableBusy)?;
        let Table {
            rows,
            graph,
            context,
            adapter,
            webgl,
            solid_retirement,
            ..
        } = &mut *table;
        let (Some(graph), Some(context), Some(adapter)) =
            (graph.as_mut(), context.as_ref(), adapter.as_ref())
        else {
            return Err(VolumeRefusal::TierCUnavailable);
        };
        let index = row_index(viewport).map_err(graph_refusal)?;
        let row = rows
            .get(index)
            .and_then(Option::as_ref)
            .filter(|row| row.active == SurfaceRow::Solid)
            .and_then(|row| row.solid)
            .ok_or(VolumeRefusal::SegMode)?;
        let old_bytes = graph
            .solid_surface_bytes(row)
            .ok_or(VolumeRefusal::SegSurface)?;
        if camera.extent == previous.extent {
            return Ok(old_bytes);
        }
        solid_retirement.observe_submission(graph.submissions())?;
        let (write, depth_available) = solid_camera_allowance(graph, row, available)?;
        let depth = ocelli_render::RenderGraph::prepare_solid_surface_depth(
            context,
            camera.extent,
            depth_available,
        )
        .map_err(|error| match error {
            ocelli_render::GraphError::SolidSurface(ocelli_render::SolidSurfaceError::Budget) => {
                VolumeRefusal::SegBudget
            }
            _ => graph_refusal(error),
        })?;
        let configure = |graph: &mut ocelli_render::RenderGraph,
                         [width, height]: [u32; 2],
                         gpu_canvas: bool| {
            graph
                .reconfigure_surface(context, adapter, row, (width, height))
                .map_err(graph_refusal)?;
            if gpu_canvas && (canvas.width() != width || canvas.height() != height) {
                canvas.set_width(width);
                canvas.set_height(height);
            }
            Ok::<(), VolumeRefusal>(())
        };
        let gpu_canvas = webgl.is_none();
        configure(graph, camera.extent, gpu_canvas)?;
        let mut old_depth = None;
        let outcome = (|| {
            old_depth = Some(
                graph
                    .replace_solid_surface_depth(context, row, depth, camera)
                    .map_err(graph_refusal)?,
            );
            solid_retirement.add_upload(write)?;
            present_solid(graph, context, webgl, row, index)?;
            graph
                .solid_surface_bytes(row)
                .ok_or(VolumeRefusal::SegSurface)
        })();
        solid_retirement.observe_submission(graph.submissions())?;
        if outcome.is_err() && configure(graph, previous.extent, gpu_canvas).is_ok() {
            if let Some(depth) = old_depth {
                let previous_bytes = depth.retained_bytes();
                match graph.replace_solid_surface_depth(context, row, depth, previous) {
                    Ok(candidate_depth) => {
                        solid_retirement.retire(candidate_depth.retained_bytes(), false)?;
                        solid_retirement.add_upload(write)?;
                        let _ = present_solid(graph, context, webgl, row, index);
                    }
                    Err(_) => solid_retirement.retire(previous_bytes, false)?,
                }
            } else {
                let _ = present_solid(graph, context, webgl, row, index);
            }
        } else if let Some(depth) = old_depth {
            solid_retirement.retire(depth.retained_bytes(), false)?;
        }
        solid_retirement.observe_submission(graph.submissions())?;
        solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
        outcome
    })
}

/// Retire a cell's retained solid row. Move back to its plane row
/// only when the solid row still owns the visible target.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_release_solid_row(viewport: u32) -> Result<(), crate::volume::VolumeRefusal> {
    use crate::volume::{VolumeRefusal, graph_refusal};
    TABLE.with(|table| {
        let mut table = table
            .try_borrow_mut()
            .map_err(|_| VolumeRefusal::TableBusy)?;
        let index = row_index(viewport).map_err(graph_refusal)?;
        let Table {
            rows,
            graph,
            context,
            webgl,
            solid_retirement,
            ..
        } = &mut *table;
        let Some(row) = rows.get_mut(index).and_then(Option::as_mut) else {
            return Ok(());
        };
        let Some(id) = row.solid else { return Ok(()) };
        let graph = graph.as_mut().ok_or(VolumeRefusal::DeviceLost)?;
        if row.active == SurfaceRow::Solid {
            graph.move_surface(id, row.id).map_err(graph_refusal)?;
            row.active = SurfaceRow::Plane;
        }
        retire_solid_row(graph, solid_retirement, id)?;
        row.solid = None;
        if let Some(context) = context {
            solid_retirement.poll(context, webgl.as_ref().map(|webgl| &webgl.source));
        }
        Ok(())
    })
}

/// Return one cell's slab row id, registering the row at the cell's first
/// slab request, AC15: the row registers with `Pass::Slab` through
/// `register_volume_slab_row` and the table tracks its id beside the plane
/// row's, so every later request reuses it and one registration is one
/// row. A graph with no free slot refuses `slab-capacity` and registers
/// nothing, the cell keeping its plane.
///
/// # Errors
///
/// [`VolumeRefusal::SlabCapacity`] when the graph is full, and a
/// [`VolumeRefusal::Graph`] for a busy table, a viewport with no row, or
/// no device.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_slab_row(viewport: u32) -> Result<ViewportId, crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "viewport table is busy".to_owned(),
            ));
        };
        let index = row_index(viewport)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        let Table {
            context,
            graph,
            rows,
            ..
        } = &mut *table;
        if let Some(id) = rows
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|row| row.slab)
        {
            return Ok(id);
        }
        if rows.get(index).and_then(Option::as_ref).is_none() {
            return Err(crate::volume::VolumeRefusal::Graph(
                "this viewport has no surface".to_owned(),
            ));
        }
        let (Some(context), Some(graph)) = (context.as_ref(), graph.as_mut()) else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "no device is open".to_owned(),
            ));
        };
        let id = crate::volume::register_volume_slab_row(graph, context)?;
        if let Some(row) = rows.get_mut(index).and_then(Option::as_mut) {
            row.slab = Some(id);
        }
        Ok(id)
    })
}

/// Move one cell's surface between its plane row and its slab row through
/// the graph's `move_surface`, ruling OQ1: `to_slab` names the direction,
/// a slab request moving the cell's one canvas to its slab row and a plane
/// request moving it back. The plan is the host state machine's
/// ([`crate::surface_state`]) and is the answer this returns, the wasm32
/// glue applying it rather than deciding itself: the machine's
/// `moves_surface` gates the graph move, and the caller's move back asks
/// the machine's `refusal_restores` which row a refusal restores, D3's
/// lead ruling after slice 4 review pass 1. A returned `Stay` is the no-op
/// the repeated slab request and the plane path's every draw take, and a
/// refused move leaves the surface where it was, the graph's own contract.
///
/// # Errors
///
/// A [`VolumeRefusal::Graph`] for a busy table, a viewport with no row, no
/// device, a cell with no slab row, or the move's own refusal.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_move_surface(
    viewport: u32,
    to_slab: bool,
) -> Result<crate::surface_state::MovePlan, crate::volume::VolumeRefusal> {
    volume_move_surface_to(
        viewport,
        if to_slab {
            SurfaceRow::Slab
        } else {
            SurfaceRow::Plane
        },
    )
}

/// Move a cell's surface to an already registered row.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_move_surface_to(
    viewport: u32,
    target: SurfaceRow,
) -> Result<crate::surface_state::MovePlan, crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "viewport table is busy".to_owned(),
            ));
        };
        let index = row_index(viewport)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        let Table { graph, rows, .. } = &mut *table;
        let row = rows
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(crate::volume::VolumeRefusal::NoCell)?;
        let state = row.state();
        let plan = state.move_to(target);
        if matches!(
            plan,
            crate::surface_state::MovePlan::RefusedNoSlabRow
                | crate::surface_state::MovePlan::RefusedNoRayRow
                | crate::surface_state::MovePlan::RefusedNoSolidRow
        ) {
            return Err(crate::volume::VolumeRefusal::Graph(
                "this cell has no requested surface row".to_owned(),
            ));
        }
        let Some(destination) = plan.destination() else {
            return Ok(plan);
        };
        let from = row
            .row(state.holds())
            .ok_or(crate::volume::VolumeRefusal::NoCell)?;
        let to = row
            .row(destination)
            .ok_or(crate::volume::VolumeRefusal::NoCell)?;
        let Some(graph) = graph.as_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "no device is open".to_owned(),
            ));
        };
        graph
            .move_surface(from, to)
            .map_err(crate::volume::graph_refusal)?;
        row.active = state.after_move(plan).holds();
        Ok(plan)
    })
}

/// The drawn still index of one cell's staged slab, read from the graph's
/// held stamp on the cell's slab row, the wasm32 export's seam for the
/// slab facts record, S3's lead ruling after slice 4 review pass 1. The
/// record names what the graph staged, never the request a skipped stage
/// left unanswered. `None` for a busy table, a viewport with no row, a
/// cell with no slab row, or a row the graph holds no slab stamp for.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_held_slab_index(viewport: u32) -> Option<f64> {
    TABLE.with(|table| {
        let Ok(table) = table.try_borrow() else {
            return None;
        };
        let index = row_index(viewport).ok()?;
        let slab_id = table
            .rows
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|row| row.slab)?;
        let graph = table.graph.as_ref()?;
        graph.held_slab(slab_id).map(|tag| tag.plane().index())
    })
}

/// Release one cell's slab row, the canvas half of a series replace, D5's
/// lead ruling after slice 4 review pass 1: the old series' staged slab
/// dies with its row, so a later tick can never redraw the old series'
/// slab and the graph slot returns to the table, AC15's capacity rule.
/// When the slab row holds the surface the surface moves back to the
/// plane row first, the machine's own move plan, the same transition a
/// plane draw runs. A cell with no row or no slab row releases nothing.
///
/// # Errors
///
/// A [`VolumeRefusal::Graph`] for a busy table, a viewport with no row,
/// no device, or the move's or the removal's own refusal.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_release_slab_row(viewport: u32) -> Result<(), crate::volume::VolumeRefusal> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "viewport table is busy".to_owned(),
            ));
        };
        let index = row_index(viewport)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        let Some(slab_id) = table
            .rows
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|row| row.slab)
        else {
            return Ok(());
        };
        let Table { graph, rows, .. } = &mut *table;
        let row = rows
            .get_mut(index)
            .and_then(Option::as_mut)
            .ok_or(crate::volume::VolumeRefusal::NoCell)?;
        // The surface moves back before the row releases, the machine's
        // plane plan: a slab-held surface moved back, a plane-held one
        // staying put, so the removal never strands the surface on a row
        // the table no longer names.
        let Some(graph) = graph.as_mut() else {
            return Err(crate::volume::VolumeRefusal::Graph(
                "no device is open".to_owned(),
            ));
        };
        if row.active == SurfaceRow::Slab {
            graph
                .move_surface(slab_id, row.id)
                .map_err(crate::volume::graph_refusal)?;
            row.active = SurfaceRow::Plane;
        }
        graph
            .remove(slab_id)
            .map_err(|error| crate::volume::VolumeRefusal::Graph(error.to_string()))?;
        row.slab = None;
        Ok(())
    })
}

/// Rebuild the device on the retained adapter, the volume recovery
/// driver's entry, AC22. The context and the adapter are taken out of the
/// table for the await and put back after, whichever way the rebuild ends,
/// so no table borrow is held across it. On a rebuild the answer carries
/// the rebuilt device's [`Recovered`], whose pipelines the driver
/// reinstalls through [`volume_install_recovered`] before any re-show
/// draw, `gpu.rs recover`'s contract line that the caller reinstalls the
/// pipelines, review D3.
///
/// # Errors
///
/// The table is busy, no device is open, or `GpuContext::recover` refused.
#[cfg(feature = "volume-worker")]
pub(crate) async fn volume_recover_device() -> Result<Recovered, String> {
    let taken = TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err("viewport table is busy".to_owned());
        };
        if table.context.is_none() || table.adapter.is_none() {
            return Err("no device is open".to_owned());
        }
        match (table.context.take(), table.adapter.take()) {
            (Some(context), Some(adapter)) => Ok((context, adapter)),
            (context, adapter) => {
                table.context = context;
                table.adapter = adapter;
                Err("no device is open".to_owned())
            }
        }
    });
    let (mut context, adapter) = match taken {
        Ok(taken) => taken,
        Err(message) => return Err(message),
    };
    let rebuilt = context.recover(&adapter).await;
    // Either way the context and the adapter go back: the table is the
    // one owner of the device, and a caller that retries after a refusal
    // must see the same loss it started from. Review N6: the put-back
    // borrow cannot fail on one thread with no borrow held across the
    // await, so a failure here is a named error rather than a silent
    // drop of the device for the session.
    let outcome = TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err("the viewport table stayed busy, so the rebuilt device is \
                 lost for the session"
                .to_owned());
        };
        table.context = Some(context);
        table.adapter = Some(adapter);
        Ok(())
    });
    match outcome {
        Ok(()) => {}
        Err(message) => return Err(message),
    }
    rebuilt.map_err(|error| error.to_string())
}

/// Reinstall the resources a recovery rebuilt, the driver's call after
/// `volume_recover_device` answers, review D3. `RenderGraph::
/// install_recovered` recompiles the pipelines on the rebuilt device and
/// drops every per-viewport object the dead device owned, the surfaces
/// included, so the driver re-attaches each GPU cell's canvas through
/// [`volume_rebind_surface`] before any re-show draw.
///
/// # Errors
///
/// The table is busy, no device is open, or the graph is gone.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_install_recovered(recovered: &Recovered) -> Result<(), String> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err("viewport table is busy".to_owned());
        };
        let Table {
            context,
            adapter,
            graph,
            webgl,
            solid_retirement,
            ..
        } = &mut *table;
        let (Some(context), Some(graph)) = (context.as_ref(), graph.as_mut()) else {
            return Err("no device is open".to_owned());
        };
        crate::volume::install_recovered_sets_slab_max(graph, context, recovered);
        *solid_retirement = solid_retirement::SolidRetirement::default();
        solid_retirement
            .observe_submission(graph.submissions())
            .map_err(|error| format!("{error:?}"))?;
        if let (Some(webgl), Some(adapter)) = (webgl, adapter) {
            let (surface, format) = create_webgl_volume_surface(context, adapter, webgl)?;
            if format != graph.color_format() {
                return Err("the recovered WebGL2 surface changed format".to_owned());
            }
            graph
                .bind_volume_surface(context, surface)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    })
}

/// Re-attach one GPU cell's canvas after a recovery, the driver's call per
/// GPU cell before its re-show, review D3. The surface is created from the
/// cell's own retained canvas, then configured at the cell's extent before
/// the graph binds it, `bind_surface`'s documented contract, D2's ruling,
/// because the first re-show's tick acquires from every re-attached
/// surface, the GPU cell that holds no plane included. The viewport's GPU
/// slot is recreated through `rebind_stored`, D1's ruling, because
/// `install_recovered` dropped it and a later `show_ortho` would refuse
/// `NotRebound` against it.
///
/// # Errors
///
/// The table is busy, no device is open, the viewport has no row, or the
/// surface, configure, bind or rebind refused.
#[cfg(feature = "volume-worker")]
pub(crate) fn volume_rebind_surface(
    viewport: u32,
    canvas: &OffscreenCanvas,
    extent: (u32, u32),
) -> Result<(), String> {
    TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err("viewport table is busy".to_owned());
        };
        let Table {
            context,
            adapter,
            graph,
            rows,
            webgl,
            ..
        } = &mut *table;
        let index = row_index(viewport).map_err(|error| error.to_string())?;
        let (Some(context), Some(adapter), Some(graph)) =
            (context.as_ref(), adapter.as_ref(), graph.as_mut())
        else {
            return Err("no device is open".to_owned());
        };
        let id = rows
            .get(index)
            .and_then(Option::as_ref)
            .map(|row| row.id)
            .ok_or_else(|| "this viewport has no surface".to_owned())?;
        let mut surface = if webgl.is_some() {
            None
        } else {
            Some(
                context
                    .attach_target(wgpu::SurfaceTarget::OffscreenCanvas(canvas.clone()))
                    .map_err(|error| error.to_string())?,
            )
        };
        // D2, the lead ruling after slice C2b review pass 2, consumed
        // through N3's seam after slice C2b review pass 3: the driver runs
        // exactly `rebind_steps`' steps in their order, the surface
        // configures before the graph binds it, `bind_surface`'s
        // documented contract, on every path that binds one, this one
        // included, and the stored slot is recreated last. The first
        // re-show's tick acquires from every re-attached surface, so a GPU
        // cell that holds no plane, which no re-show reconfigures, is
        // configured here or never. The surface is handed to the loop in
        // an owned slot because `bind_surface` consumes it. F-253 slice 4:
        // the list runs to its end, the stored rebind no longer returning
        // early, because a cell whose table tracks a slab row rebinds that
        // row after its plane row's stored rebind, `rebind_steps`' own
        // list. The surface moves nowhere here, D2's lead ruling after
        // slice 3b review pass 1: it moves to the slab row only once the
        // slab re-show's admission succeeds, `slab_reshow_steps`'s plan.
        // The loop itself is the host-compiled `rebind_loop`, S1's lead
        // ruling after slice 4 review pass 4: this code supplies the
        // steps and the flag application, the loop placing the reset.
        let row = rows.get(index).and_then(Option::as_ref);
        let held_slab = row.map(|row| row.slab.is_some()).unwrap_or(false);
        let on_slab = row.is_some_and(|row| row.state().on_slab());
        let slab_id = row.and_then(|row| row.slab);
        let ray_id = row.and_then(|row| row.ray);
        let solid_id = row.and_then(|row| row.solid);
        // S1's lead ruling after slice 4 review pass 4: the loop is the
        // host-compiled `rebind_loop`, this code supplying its wasm32
        // steps and the flag application, the loop placing the reset at
        // the step its own ordering names.
        crate::volume::rebind_loop(
            on_slab,
            held_slab,
            |step| match step {
                crate::volume::RebindStep::Configure => {
                    if webgl.is_some() {
                        return Ok(());
                    }
                    let held = surface.as_ref().unwrap_or_else(|| {
                        unreachable!("the surface is bound once, at the seam's bind step")
                    });
                    let format = context
                        .configure_viewport(held, adapter, extent)
                        .map_err(|error| error.to_string())?;
                    if format != graph.color_format() {
                        return Err(
                            "the surface format is not the format the graph was compiled for"
                                .to_owned(),
                        );
                    }
                    Ok(())
                }
                crate::volume::RebindStep::Bind => {
                    if webgl.is_some() {
                        return graph
                            .configure_volume_cell(context, adapter, index, id, extent)
                            .map_err(|error| error.to_string());
                    }
                    let held = surface.take().unwrap_or_else(|| {
                        unreachable!("the surface is bound once, at the seam's bind step")
                    });
                    graph
                        .bind_surface(id, held, extent)
                        .map_err(|error| error.to_string())
                }
                // D1's ruling: the row owns a stored extent, so the rebind
                // goes through `rebind_stored`, and the caller uploads
                // again through `reshow_gpu`'s `show_ortho`.
                crate::volume::RebindStep::RebindStored => {
                    crate::volume::rebind_volume_row(graph, context, adapter, id)
                }
                // F-253 slice 4: the slab row rebinds through the graph's
                // `rebind`, which this row's own placeholder views feed,
                // the slab row owning no stored texture for `rebind` to
                // refuse, and the recreated slot clears the row's
                // `held_slab` with it, slice 2b's D3 ruling. The slab
                // re-show then re-stages the binding beside the retained
                // image, and the surface moves to the row only once that
                // admission succeeds, `slab_reshow_steps`'s plan, never
                // here in the re-attach.
                crate::volume::RebindStep::RebindSlabRow => {
                    let slab_id = slab_id
                        .ok_or_else(|| "the cell's slab row is not registered".to_owned())?;
                    let target =
                        crate::volume::placeholder_target(context.device(), graph.color_format());
                    let source = crate::volume::placeholder_source(context.device());
                    graph
                        .rebind(context, slab_id, target, source)
                        .map_err(|error| error.to_string())
                }
            },
            // S2's lead ruling after slice 4 review pass 3: the flag the
            // table keeps is applied where the loop places it, the
            // machine's answer at the bind step.
            |flag| {
                if let Some(row) = rows.get_mut(index).and_then(Option::as_mut) {
                    row.active = if flag {
                        SurfaceRow::Slab
                    } else {
                        SurfaceRow::Plane
                    };
                }
            },
        )?;
        if let Some(ray) = ray_id {
            // The recovery re-show registers and admits against fresh limits.
            graph.remove(ray.id).map_err(|error| error.to_string())?;
            if let Some(row) = rows.get_mut(index).and_then(Option::as_mut) {
                row.ray = None;
            }
        }
        if let Some(id) = solid_id {
            graph.remove(id).map_err(|error| error.to_string())?;
            if let Some(row) = rows.get_mut(index).and_then(Option::as_mut) {
                row.solid = None;
            }
        }
        // The steps ran. The flag the table keeps followed the bind step
        // itself, S2's lead ruling after slice 4 review pass 2, so a step
        // failing after it left through the `?` with the flag already
        // false.
        Ok(())
    })
}

#[cfg(feature = "volume-worker")]
fn create_webgl_volume_surface(
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    webgl: &WebGlVolume,
) -> Result<(wgpu::Surface<'static>, wgpu::TextureFormat), String> {
    let surface = context
        .attach_target(wgpu::SurfaceTarget::OffscreenCanvas(webgl.source.clone()))
        .map_err(|error| error.to_string())?;
    let format = context
        .configure_volume_surface(&surface, adapter, (1, 1))
        .map_err(|error| error.to_string())?;
    Ok((surface, format))
}

fn create_canvas_surface(
    context: &GpuContext,
    adapter: &ResolvedAdapter,
    canvas: OffscreenCanvas,
    extent: (u32, u32),
) -> Result<(wgpu::Surface<'static>, wgpu::TextureFormat), String> {
    let surface = context
        .attach_target(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
        .map_err(|error| error.to_string())?;
    let format = context
        .configure_viewport(&surface, adapter, extent)
        .map_err(|error| error.to_string())?;
    Ok((surface, format))
}

struct WorkerAdapter {
    adapter: ResolvedAdapter,
    #[cfg(feature = "volume-worker")]
    webgl: Option<WebGlVolume>,
}

async fn resolve_worker_adapter() -> Option<WorkerAdapter> {
    let mut clock = browser_clock();
    if let Some(adapter) = resolve_adapter(TierRequest::Auto, &mut clock).await {
        return Some(WorkerAdapter {
            adapter,
            #[cfg(feature = "volume-worker")]
            webgl: None,
        });
    }
    #[cfg(feature = "volume-worker")]
    {
        let canvas = OffscreenCanvas::new(1, 1).ok()?;
        let target = wgpu::SurfaceTarget::OffscreenCanvas(canvas.clone());
        if let ocelli_render::WebGlProbe::Opened(opened) =
            ocelli_render::resolve_webgl(target, &mut clock).await
        {
            return Some(WorkerAdapter {
                adapter: opened.adapter,
                webgl: Some(WebGlVolume::new(canvas)?),
            });
        }
    }
    None
}

async fn ensure_device() -> Result<(), String> {
    let phase = TABLE.with(|table| {
        let Ok(mut table) = table.try_borrow_mut() else {
            return Err("viewport table is busy".to_owned());
        };
        if table.context.is_some() {
            return Ok(OpenPhase::Ready);
        }
        if table.unavailable {
            return Ok(OpenPhase::Unavailable);
        }
        if table.opening {
            return Err("a device open is already in progress".to_owned());
        }
        table.opening = true;
        Ok(OpenPhase::Open)
    })?;
    match phase {
        OpenPhase::Ready => Ok(()),
        OpenPhase::Unavailable => {
            Err("tier C opens no device, so no surface was attached".to_owned())
        }
        OpenPhase::Open => {
            let opened = open_session().await;
            TABLE.with(|table| {
                let Ok(mut table) = table.try_borrow_mut() else {
                    return Err("viewport table is busy".to_owned());
                };
                table.opening = false;
                match opened {
                    Ok(Some((adapter, context))) => {
                        table.unavailable = false;
                        table.adapter = Some(adapter);
                        table.context = Some(context);
                        // S4's amendment to slice 4: the slab admission's
                        // 3D-texture ceiling is the adapter's own
                        // `max_texture_dimension_3d`, reported through the
                        // opened context's caps, set here and again after
                        // every recovery. The 256 floor stays only as the
                        // value before a device opens.
                        #[cfg(feature = "volume-worker")]
                        if let Some(context) = table.context.as_ref() {
                            crate::volume::set_slab_max_from_context(context.caps().max_tex_3d);
                        }
                        Ok(())
                    }
                    Ok(None) => {
                        table.unavailable = true;
                        table.tier = Some("C");
                        Err("tier C opens no device, so no surface was attached".to_owned())
                    }
                    Err(message) => Err(message),
                }
            })
        }
    }
}

async fn open_session() -> Result<Option<(ResolvedAdapter, GpuContext)>, String> {
    // One detection per worker, the lead ruling after slice D review pass 3:
    // the adapter `resolved_tier` kept opens the session, and only an
    // unbound table resolves. The adapter is taken out so the borrow never
    // crosses the await, and returns on a refusal, because on wasm32
    // `ResolvedAdapter::open` asks for a fresh adapter, so a probe-consumed
    // one is not a dead one.
    let retained = TABLE.with(|table| {
        table
            .try_borrow_mut()
            .ok()
            .and_then(|mut table| table.adapter.take())
    });
    let adapter = match retained {
        Some(adapter) => adapter,
        None => {
            let Some(chosen) = resolve_worker_adapter().await else {
                return Ok(None);
            };
            #[cfg(feature = "volume-worker")]
            TABLE.with(|table| {
                if let Ok(mut table) = table.try_borrow_mut() {
                    table.webgl = chosen.webgl;
                }
            });
            chosen.adapter
        }
    };
    let context = match adapter.open().await {
        Ok(context) => context,
        Err(error) => {
            TABLE.with(|table| {
                if let Ok(mut table) = table.try_borrow_mut()
                    && table.adapter.is_none()
                {
                    table.adapter = Some(adapter);
                }
            });
            return Err(error.to_string());
        }
    };
    Ok(Some((adapter, context)))
}

fn attach_bound(
    table: &mut Table,
    index: usize,
    canvas: OffscreenCanvas,
    extent: (u32, u32),
) -> Result<(), String> {
    if table.unavailable {
        return Err("tier C opens no device, so no surface was attached".to_owned());
    }
    let mut context = table
        .context
        .take()
        .ok_or_else(|| "tier C opens no device, so no surface was attached".to_owned())?;
    let outcome = attach_with_context(&mut context, table, index, canvas, extent);
    table.context = Some(context);
    outcome
}

fn attach_with_context(
    context: &mut GpuContext,
    table: &mut Table,
    index: usize,
    canvas: OffscreenCanvas,
    extent: (u32, u32),
) -> Result<(), String> {
    let adapter = table
        .adapter
        .as_ref()
        .ok_or_else(|| "tier C opens no device, so no surface was attached".to_owned())?;
    #[cfg(feature = "volume-worker")]
    let (mut surface, format) = if let Some(webgl) = table.webgl.as_ref() {
        if let Some(graph) = &table.graph {
            (None, graph.color_format())
        } else {
            let (surface, format) = create_webgl_volume_surface(context, adapter, webgl)?;
            (Some(surface), format)
        }
    } else {
        let (surface, format) = create_canvas_surface(context, adapter, canvas.clone(), extent)?;
        (Some(surface), format)
    };
    #[cfg(not(feature = "volume-worker"))]
    let (surface, format) = create_canvas_surface(context, adapter, canvas, extent)?;
    if table.graph.is_none() {
        #[cfg(not(feature = "volume-worker"))]
        let graph =
            RenderGraph::new(context, CAPACITY, format).map_err(|error| error.to_string())?;
        #[cfg(feature = "volume-worker")]
        let graph = RenderGraph::new_with_solid_surfaces(context, CAPACITY, format)
            .map_err(|error| error.to_string())?;
        #[cfg(feature = "volume-worker")]
        let graph = {
            let mut graph = graph;
            if table.webgl.is_some() {
                let created = surface
                    .take()
                    .ok_or_else(|| "the volume surface was not created".to_owned())?;
                graph
                    .bind_volume_surface(context, created)
                    .map_err(|error| error.to_string())?;
            }
            graph
        };
        table.graph = Some(graph);
    } else if table
        .graph
        .as_ref()
        .is_some_and(|graph| graph.color_format() != format)
    {
        return Err("the surface format is not the format the graph was compiled for".to_owned());
    }
    let existing = table
        .rows
        .get(index)
        .and_then(Option::as_ref)
        .map(|row| row.id);
    let id = if let Some(id) = existing {
        id
    } else {
        // D1, the lead ruling after slice C2b review pass 3: the volume
        // build registers the row as a stored texture at the cell's extent,
        // so `show_ortho`'s upload finds a stored extent and the volume
        // plane draws, and the recovery's `rebind_stored` finds the row it
        // recreates. Every other build keeps the render worker's own stack
        // path, a caller-view registration over the placeholder views,
        // because `mod volume` compiles only beside `volume-worker` and no
        // stack story asked for a stored row.
        #[cfg(feature = "volume-worker")]
        let registered = {
            let Some(adapter) = table.adapter.as_ref() else {
                return Err("tier C opens no device, so no surface was attached".to_owned());
            };
            let Some(graph) = table.graph.as_mut() else {
                return Err("the render graph was not created".to_owned());
            };
            crate::volume::register_volume_row(graph, context, adapter, extent)?
        };
        #[cfg(not(feature = "volume-worker"))]
        let registered = {
            let Some(graph) = table.graph.as_mut() else {
                return Err("the render graph was not created".to_owned());
            };
            let (target, source) = placeholder_views(context.device(), format);
            graph
                .register(
                    context,
                    target,
                    source,
                    stack_pass(),
                    StoredRoute::PreApplied,
                )
                .map_err(|error| error.to_string())?
        };
        registered
    };
    let Some(graph) = table.graph.as_mut() else {
        return Err("the render graph was not created".to_owned());
    };
    #[cfg(feature = "volume-worker")]
    let binding = if let (Some(webgl), Some(adapter)) = (&mut table.webgl, &table.adapter) {
        WebGlVolume::make_cell(canvas).and_then(|destination| {
            let cell = webgl
                .cells
                .get_mut(index)
                .ok_or_else(|| "volume cell is outside the table".to_owned())?;
            graph
                .configure_volume_cell(context, adapter, index, id, extent)
                .map_err(|error| error.to_string())?;
            *cell = Some(destination);
            Ok(())
        })
    } else {
        let surface = surface.ok_or_else(|| "the volume surface was not created".to_owned())?;
        graph
            .bind_surface(id, surface, extent)
            .map_err(|error| error.to_string())
    };
    #[cfg(not(feature = "volume-worker"))]
    let binding = graph
        .bind_surface(id, surface, extent)
        .map_err(|error| error.to_string());
    if let Err(error) = binding {
        if existing.is_none() {
            let _ = graph.remove(id);
        }
        return Err(error);
    }
    // S6's lead ruling after slice 4 review pass 1: re-attaching a canvas
    // to a cell that already has a row applies the state machine's
    // reattach plan. While the plane row holds the surface the slab row is
    // unbound and its id is kept, AC15's reuse. While the slab row holds
    // the old surface the slab row's graph slot is released through
    // `remove` and the id cleared, a later slab request registering a
    // fresh row, so none of the eight slots leaks with a dropped id.
    // Either way the new surface binds to the plane row, so the flag says
    // plane.
    let prior = table
        .rows
        .get(index)
        .and_then(Option::as_ref)
        .map(|row| (row.slab, row.ray, row.solid, row.state()));
    let (slab, active) = match prior {
        Some((slab, ray, solid, state)) => {
            let plan = state.reattach_plan();
            // N4's lead ruling after slice 4 review pass 2: the flag the
            // table keeps is the machine's answer to which row holds the
            // surface after the re-attach, not a literal at both arms.
            let active = plan.holds_after();
            if let Some(ray) = ray {
                graph.remove(ray.id).map_err(|error| error.to_string())?;
                graph.release_unused_volume_ray_bricks(ray.residency);
            }
            if let Some(id) = solid {
                #[cfg(feature = "volume-worker")]
                {
                    retire_solid_row(graph, &mut table.solid_retirement, id)
                        .map_err(|error| format!("{error:?}"))?;
                    table
                        .solid_retirement
                        .poll(context, table.webgl.as_ref().map(|webgl| &webgl.source));
                }
                #[cfg(not(feature = "volume-worker"))]
                graph.remove(id).map_err(|error| error.to_string())?;
            }
            let slab = match plan {
                crate::surface_state::ReattachPlan::KeepSlabRow => slab,
                crate::surface_state::ReattachPlan::ReleaseSlabRow => {
                    if let Some(slab_id) = slab {
                        let Some(graph) = table.graph.as_mut() else {
                            return Err("the render graph was not created".to_owned());
                        };
                        graph.remove(slab_id).map_err(|error| error.to_string())?;
                    }
                    None
                }
            };
            (slab, active)
        }
        None => (None, SurfaceRow::Plane),
    };
    if let Some(slot) = table.rows.get_mut(index) {
        *slot = Some(ViewportRow {
            id,
            slab,
            ray: None,
            solid: None,
            active,
        });
    }
    Ok(())
}

// D1, the lead ruling after slice C2b review pass 3: the render worker's
// own stack registration, the one the shared attach path ran before the
// stored ruling. The volume build registers through the volume module's
// stored path instead, so these compile only where the stack path does.

/// The placeholder source view, one 1 by 1 samplable texture, the
/// stand-in for the sample source the pass never reads: the stack path's
/// registration and the volume module's slab row share the one
/// descriptor, N2's ruling after slice 4 review pass 1. The slab pass's
/// value and mask textures are its own staging, `stage_slab`'s bind
/// groups, so the placeholder only satisfies the slot's shape.
pub(crate) fn placeholder_source_view(device: &wgpu::Device) -> wgpu::TextureView {
    let source = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli canvas placeholder source"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    source.create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(not(feature = "volume-worker"))]
fn placeholder_views(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::TextureView, wgpu::TextureView) {
    let source = placeholder_source_view(device);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ocelli canvas placeholder"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    // D1, the lead ruling after slice 4 review pass 2: the source is
    // already the view `placeholder_source_view` returned, and wgpu
    // 30.0.1's `TextureView` has no `create_view` of its own.
    (
        target.create_view(&wgpu::TextureViewDescriptor::default()),
        source,
    )
}

#[cfg(not(feature = "volume-worker"))]
fn stack_pass() -> Pass {
    Pass::Stack(StackPass {
        voi: VoiParams {
            center: 0.0,
            width: 1.0,
            slope: 1.0,
            intercept: 0.0,
            ymin: 0.0,
            ymax: 255.0,
            fn_kind: 0,
            invert: 0,
        },
        blend: BlendMode::Composite,
    })
}

fn browser_clock() -> impl FnMut() -> u64 {
    let origin = performance_now_millis();
    move || {
        let elapsed = performance_now_millis() - origin;
        saturating_u64(elapsed * 1_000_000.0)
    }
}

fn performance_now_millis() -> f64 {
    let global = js_sys::global();
    let Ok(performance) = js_sys::Reflect::get(&global, &JsValue::from_str("performance")) else {
        return 0.0;
    };
    let Ok(now) = js_sys::Reflect::get(&performance, &JsValue::from_str("now")) else {
        return 0.0;
    };
    let Ok(now) = now.dyn_into::<js_sys::Function>() else {
        return 0.0;
    };
    let Ok(value) = now.call0(&performance) else {
        return 0.0;
    };
    value.as_f64().unwrap_or(0.0)
}

/// Draw the four section 18.3 rows on a GL-only instance and return JSON.
///
/// The named user is `tools/tier-b/run.mjs`. The shipped module does not
/// carry `tier-b-probe`, so this export is absent from the measured artefact.
/// The readback is the test. It is not a product path.
#[cfg(feature = "tier-b-probe")]
#[wasm_bindgen(js_name = tierBSection183)]
pub async fn tier_b_section_183(canvas: OffscreenCanvas) -> String {
    use ocelli_render::{
        Section183Error, Tier, WebGlProbe, read_section_18_3, resolve_webgl, stored_format_name,
    };

    let mut clock = browser_clock();
    let probe = resolve_webgl(wgpu::SurfaceTarget::OffscreenCanvas(canvas), &mut clock).await;
    match probe {
        WebGlProbe::NoAdapter { reason } => {
            json_report("no-adapter", "", "", "", "", &reason, None)
        }
        WebGlProbe::Demoted { name, decided_by } => json_report(
            "demoted",
            "C",
            &name,
            "",
            decided_label(decided_by),
            "the WebGL adapter resolved tier C",
            None,
        ),
        WebGlProbe::Opened(opened) => {
            let tier = crate::tier_label::tier_name(opened.adapter.resolution().caps.tier);
            let renderer = match opened.adapter.resolution().evidence.candidate.as_ref() {
                Some(candidate) => candidate.name.clone(),
                None => String::new(),
            };
            let decided = decided_label(opened.adapter.resolution().evidence.decided_by);
            let mut context = match opened.adapter.open().await {
                Ok(context) => context,
                Err(error) => {
                    return json_report(
                        "unavailable",
                        tier,
                        &renderer,
                        "",
                        decided,
                        &error.to_string(),
                        None,
                    );
                }
            };
            if context.caps().tier == Tier::Cpu {
                return json_report(
                    "demoted",
                    "C",
                    &renderer,
                    "",
                    decided,
                    "open resolved tier C",
                    None,
                );
            }
            match read_section_18_3(&mut context, &opened.adapter) {
                Ok(pixels) => json_report(
                    "drew",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    stored_format_name(pixels.format),
                    decided,
                    "",
                    Some(&pixels),
                ),
                Err(Section183Error::Unavailable) => json_report(
                    "unavailable",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    "",
                    decided,
                    "no preserving format or the colour target cannot be read as f32",
                    None,
                ),
                Err(Section183Error::TierC) => json_report(
                    "demoted",
                    "C",
                    &renderer,
                    "",
                    decided,
                    "the graph is unavailable on tier C",
                    None,
                ),
                Err(Section183Error::NotSubmitted) => json_report(
                    "unavailable",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    "",
                    decided,
                    "the frame was not submitted",
                    None,
                ),
                Err(Section183Error::Readback(reason)) => json_report(
                    "unavailable",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    "",
                    decided,
                    &reason,
                    None,
                ),
            }
        }
    }
}

/// Draw the two F-227 stage-one pairs on a GL-only instance and return JSON.
///
/// The named user is `tools/tier-b/run.mjs`. The shipped module does not
/// carry `tier-b-probe`, so this export is absent from the measured
/// artefact. The readback is the test. It is not a product path.
#[cfg(feature = "tier-b-probe")]
#[wasm_bindgen(js_name = tierBStageOnePairs)]
pub async fn tier_b_stage_one_pairs(canvas: OffscreenCanvas) -> String {
    use ocelli_render::{
        Section183Error, Tier, WebGlProbe, read_stage_one_pairs, resolve_webgl, stored_format_name,
    };

    let mut clock = browser_clock();
    let probe = resolve_webgl(wgpu::SurfaceTarget::OffscreenCanvas(canvas), &mut clock).await;
    match probe {
        WebGlProbe::NoAdapter { reason } => {
            pairs_report("no-adapter", "", "", "", "", &reason, None, None)
        }
        WebGlProbe::Demoted { name, decided_by } => pairs_report(
            "demoted",
            "C",
            &name,
            "",
            decided_label(decided_by),
            "the WebGL adapter resolved tier C",
            None,
            None,
        ),
        WebGlProbe::Opened(opened) => {
            let tier = crate::tier_label::tier_name(opened.adapter.resolution().caps.tier);
            let renderer = match opened.adapter.resolution().evidence.candidate.as_ref() {
                Some(candidate) => candidate.name.clone(),
                None => String::new(),
            };
            let decided = decided_label(opened.adapter.resolution().evidence.decided_by);
            let mut context = match opened.adapter.open().await {
                Ok(context) => context,
                Err(error) => {
                    return pairs_report(
                        "unavailable",
                        tier,
                        &renderer,
                        "",
                        decided,
                        &error.to_string(),
                        None,
                        None,
                    );
                }
            };
            if context.caps().tier == Tier::Cpu {
                return pairs_report(
                    "demoted",
                    "C",
                    &renderer,
                    "",
                    decided,
                    "open resolved tier C",
                    None,
                    None,
                );
            }
            match read_stage_one_pairs(&mut context, &opened.adapter) {
                Ok(pairs) => pairs_report(
                    "drew",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    stored_format_name(pairs.format),
                    decided,
                    "",
                    Some(&pairs.window_ends),
                    Some(pairs.cancellation_single),
                ),
                Err(Section183Error::Unavailable) => pairs_report(
                    "unavailable",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    "",
                    decided,
                    "no preserving format or the colour target cannot be read as f32",
                    None,
                    None,
                ),
                Err(Section183Error::TierC) => pairs_report(
                    "demoted",
                    "C",
                    &renderer,
                    "",
                    decided,
                    "the graph is unavailable on tier C",
                    None,
                    None,
                ),
                Err(Section183Error::NotSubmitted) => pairs_report(
                    "unavailable",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    "",
                    decided,
                    "the frame was not submitted",
                    None,
                    None,
                ),
                Err(Section183Error::Readback(reason)) => pairs_report(
                    "unavailable",
                    crate::tier_label::tier_name(context.caps().tier),
                    &renderer,
                    "",
                    decided,
                    &reason,
                    None,
                    None,
                ),
            }
        }
    }
}

#[cfg(feature = "tier-b-probe")]
fn pairs_report(
    status: &str,
    tier: &str,
    renderer: &str,
    format: &str,
    decided_by: &str,
    reason: &str,
    window_ends: Option<&[f32; 2]>,
    cancellation: Option<f32>,
) -> String {
    let (ends, single) = match (window_ends, cancellation) {
        (Some(ends), Some(single)) => (json_row(ends), format!("{single:?}")),
        _ => ("[0,0]".to_owned(), "0.0".to_owned()),
    };
    format!(
        "{{\"status\":\"{}\",\"tier\":\"{}\",\"renderer\":\"{}\",\"format\":\"{}\",\"decidedBy\":\"{}\",\"reason\":\"{}\",\"windowEnds\":{},\"cancellation\":{}}}",
        json_escape(status),
        json_escape(tier),
        json_escape(renderer),
        json_escape(format),
        json_escape(decided_by),
        json_escape(reason),
        ends,
        single,
    )
}

#[cfg(feature = "tier-b-probe")]
fn decided_label(decided: ocelli_render::DecidedBy) -> &'static str {
    match decided {
        ocelli_render::DecidedBy::Override => "Override",
        ocelli_render::DecidedBy::NoAdapter => "NoAdapter",
        ocelli_render::DecidedBy::NoDevice => "NoDevice",
        ocelli_render::DecidedBy::Benchmark => "Benchmark",
        ocelli_render::DecidedBy::AdapterType => "AdapterType",
        ocelli_render::DecidedBy::RendererString => "RendererString",
        ocelli_render::DecidedBy::CandidateKept => "CandidateKept",
    }
}

#[cfg(feature = "tier-b-probe")]
fn json_report(
    status: &str,
    tier: &str,
    renderer: &str,
    format: &str,
    decided_by: &str,
    reason: &str,
    pixels: Option<&ocelli_render::Section183Pixels>,
) -> String {
    let (linear, exact, cpu_linear, cpu_exact) = match pixels {
        Some(pixels) => (
            json_row(&pixels.linear),
            json_row(&pixels.linear_exact),
            json_row(&pixels.cpu_linear),
            json_row(&pixels.cpu_linear_exact),
        ),
        None => (
            "[0,0,0,0]".to_owned(),
            "[0,0,0,0]".to_owned(),
            "[0,0,0,0]".to_owned(),
            "[0,0,0,0]".to_owned(),
        ),
    };
    format!(
        "{{\"status\":\"{}\",\"tier\":\"{}\",\"renderer\":\"{}\",\"format\":\"{}\",\"decidedBy\":\"{}\",\"reason\":\"{}\",\"linear\":{},\"exact\":{},\"cpuLinear\":{},\"cpuExact\":{}}}",
        json_escape(status),
        json_escape(tier),
        json_escape(renderer),
        json_escape(format),
        json_escape(decided_by),
        json_escape(reason),
        linear,
        exact,
        cpu_linear,
        cpu_exact,
    )
}

#[cfg(feature = "tier-b-probe")]
fn json_row(values: &[f32]) -> String {
    let mut text = String::from("[");
    let mut first = true;
    for value in values {
        if !first {
            text.push(',');
        }
        first = false;
        text.push_str(&format!("{value:?}"));
    }
    text.push(']');
    text
}

#[cfg(feature = "tier-b-probe")]
fn json_escape(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other if other.is_control() => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// Saturating conversion for the browser clock.
///
/// `std::time::Instant` panics on this target, and an `as` cast is denied.
/// The probe only needs a few seconds of nanoseconds, which are exact in `f64`.
fn saturating_u64(value: f64) -> u64 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let bits = value.to_bits();
    let biased = (bits >> 52) & 0x7ff;
    let Ok(biased) = u32::try_from(biased) else {
        return u64::MAX;
    };
    if biased < 1023 {
        return 0;
    }
    let unbiased = biased - 1023;
    if unbiased >= 64 {
        return u64::MAX;
    }
    let mantissa = (bits & ((1_u64 << 52) - 1)) | (1_u64 << 52);
    if unbiased >= 52 {
        mantissa << (unbiased - 52)
    } else {
        mantissa >> (52 - unbiased)
    }
}

/// The bound canvas, its 2d context and the device extent it was bound at.
///
/// Nothing frame-sized is retained here. The presented bytes stay in the
/// session, and each blit builds its own `ImageData` over them and drops it.
struct Publication {
    context: OffscreenCanvasRenderingContext2d,
    extent: [u32; 2],
}

struct CpuSlot {
    canvas: Option<OffscreenCanvas>,
    publication: Option<Publication>,
}

thread_local! {
    static CPU_CANVAS: RefCell<CpuSlot> = const {
        RefCell::new(CpuSlot {
            canvas: None,
            publication: None,
        })
    };
}

struct StagedFrame {
    extent: [u32; 2],
    generation: u32,
}

fn stored_tier(table: &Table) -> Option<&'static str> {
    let adapter = table
        .adapter
        .as_ref()
        .map(|adapter| adapter.resolution().caps.tier);
    crate::tier_label::stored_tier_label(adapter, table.tier, table.unavailable)
}

/// The tier `resolve` kept for this worker. A retained adapter wins, so the
/// label is not replaced with the CPU canvas path.
///
/// **One detection per worker, the lead ruling after slice D review pass 3.**
/// The tier resolves through [`resolve_adapter`], and the adapter the
/// resolution kept is stored for `ensure_device`'s open, so a GPU bind never
/// runs a second detection: HLD section 7's "resolves once at startup".
/// `None` is exactly the tier that opens no device, `caps::opens_a_device`,
/// and it stores the same tier C state `open_session` would have stored.
#[wasm_bindgen(js_name = resolvedTier)]
pub async fn resolved_tier() -> String {
    let cached = TABLE.with(|table| {
        table
            .try_borrow()
            .ok()
            .and_then(|table| stored_tier(&table))
    });
    if let Some(label) = cached {
        return label.to_owned();
    }
    let resolved = resolve_worker_adapter().await;
    let label = resolved
        .as_ref()
        .map(|chosen| crate::tier_label::tier_name(chosen.adapter.resolution().caps.tier))
        .unwrap_or("C");
    TABLE.with(|table| {
        if let Ok(mut table) = table.try_borrow_mut()
            && table.adapter.is_none()
            && table.tier.is_none()
            && !table.unavailable
        {
            match resolved {
                Some(chosen) => {
                    table.adapter = Some(chosen.adapter);
                    #[cfg(feature = "volume-worker")]
                    {
                        table.webgl = chosen.webgl;
                    }
                }
                None => {
                    table.unavailable = true;
                    table.tier = Some("C");
                }
            }
        }
    });
    let chosen = TABLE.with(|table| {
        table
            .try_borrow()
            .ok()
            .and_then(|table| stored_tier(&table))
    });
    chosen.unwrap_or(label).to_owned()
}

/// Bind the session CPU raster to an owned canvas. The shell does not receive pixels.
#[wasm_bindgen(js_name = bindCpuCanvas)]
pub fn bind_cpu_canvas(
    canvas: OffscreenCanvas,
    css_width: f64,
    css_height: f64,
    dpr: f64,
) -> Result<(), String> {
    let extent = sized(&canvas, css_width, css_height, dpr).map_err(|error| error.to_string())?;
    let bound = with_session(|session| session.bind_cpu(css_width, css_height, dpr));
    let device = match bound {
        Some(Ok(device)) => device,
        Some(Err(error)) => return Err(error.to_string()),
        None => return Err("session is busy".to_owned()),
    };
    if device != [extent.0, extent.1] {
        return Err("canvas bitmap and cpu extent disagree".to_owned());
    }
    store_canvas(canvas, device)
}

/// Resize the bound CPU canvas.
///
/// The session accepts or refuses the request before the bitmap changes. An
/// unchanged device extent does not assign canvas width or height, because
/// that assignment clears the displayed frame even when the numbers match.
/// A changed extent clears the bitmap through that assignment after
/// settlement is invalidated, and the session resizes its own presented
/// buffer. The result is 1 when the bitmap was re-sized and 0 when the
/// extent was unchanged, so the video worker can republish the remembered
/// route over a bitmap the resize itself cleared, D7.
#[wasm_bindgen(js_name = resizeCpuCanvas)]
pub fn resize_cpu_canvas(css_width: f64, css_height: f64, dpr: f64) -> Result<u32, String> {
    canvas_is_bound()?;
    let extent = device_extent(css_width, css_height, dpr).map_err(|error| error.to_string())?;
    let device = match with_session(|session| session.resize_cpu(css_width, css_height, dpr)) {
        Some(Ok(device)) => device,
        Some(Err(error)) => return Err(error.to_string()),
        None => return Err("session is busy".to_owned()),
    };
    if device != [extent.0, extent.1] {
        return Err("canvas bitmap and cpu extent disagree".to_owned());
    }
    if bitmap_matches(device)? {
        return Ok(0);
    }
    let canvas = take_canvas()?;
    canvas.set_width(device[0]);
    canvas.set_height(device[1]);
    store_canvas(canvas, device)?;
    Ok(1)
}

/// Draw the committed monochrome frame, blit the presented bytes, then
/// publish kind 6.
///
/// A draw that writes nothing does not blit and does not publish. Settlement
/// stays open until `putImageData` returns, so a failed blit can be retried.
/// There is no pixel getter.
#[wasm_bindgen(js_name = publishCpuCanvas)]
pub fn publish_cpu_canvas() -> Result<(), String> {
    publish_after(stage_committed, true).map(|_| ())
}

/// Clear the bound canvas to transparent black and drop the committed frame,
/// so a resize or a settle republishes nothing. F-301.
///
/// The session drops its committed samples through
/// `Session::clear_cpu_source`, and the bound context clears its whole
/// bitmap with one `clearRect`. The canvas `width` and `height` are never
/// assigned. There is no retained image to zero: every blit builds its
/// `ImageData` over the presented frame immediately before it, so nothing
/// survives a clear. The frame cache is not touched: the caller releases
/// its series.
///
/// # Errors
///
/// The other canvas exports' string convention: no bound canvas, or the
/// busy error when the session or the canvas slot is in use.
#[wasm_bindgen(js_name = clearCpuCanvas)]
pub fn clear_cpu_canvas() -> Result<(), String> {
    canvas_is_bound()?;
    if with_session(crate::session::Session::clear_cpu_source).is_none() {
        return Err("session is busy".to_owned());
    }
    CPU_CANVAS.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return Err("cpu canvas is busy".to_owned());
        };
        let Some(publication) = slot.publication.as_ref() else {
            return Err("no cpu canvas is bound".to_owned());
        };
        publication.context.clear_rect(
            0.0,
            0.0,
            f64::from(publication.extent[0]),
            f64::from(publication.extent[1]),
        );
        Ok(())
    })
}

/// Set the monochrome display filter. Zero disables filtering.
///
/// # Errors
/// Refuses an unbound or busy session and incompatible filter codes.
#[cfg(not(any(feature = "volume-worker", feature = "video-worker")))]
#[wasm_bindgen(js_name = setCpuFilter)]
pub fn set_cpu_filter(
    #[wasm_bindgen(unchecked_param_type = "number")] value: JsValue,
) -> Result<(), String> {
    use wasm_bindgen::convert::TryFromJsValue;
    canvas_is_bound()?;
    // Check the original JS number before accepting the ABI's lossy
    // integer conversion. NaN, fractions and overflow must never mean Off.
    let code = u32::try_from_js_value_ref(&value)
        .filter(|&code| value == code)
        .ok_or_else(|| "invalid display filter code".to_owned())?;
    with_session(|session| session.set_filter(code))
        .ok_or_else(|| "session is busy".to_owned())?
        .map_err(|error| error.to_string())
}

/// Select the CPU raster's interpolation mode, F-246.
///
/// `0` is nearest and `1` is linear. This is the canvas export the render
/// worker's `commands` envelope drives: the worker applies the packed batch,
/// calls this, then publishes once through its owned canvas, and no pixel
/// value crosses to the page. The setter refuses before anything changes, so
/// a refused mode preserves the mode and every drawn byte, and an identical
/// repeat invalidates nothing, so the next publication draws nothing.
///
/// # Errors
///
/// The other canvas exports' string convention: [`RasterError`]'s own
/// message for a refused mode or an unbound raster, and the busy error when
/// the session slot is in use.
#[wasm_bindgen(js_name = setCpuInterpolation)]
pub fn set_cpu_interpolation(mode: u32) -> Result<(), String> {
    canvas_is_bound()?;
    match with_session(|session| session.set_interpolation(mode)) {
        Some(Ok(())) => Ok(()),
        Some(Err(error)) => Err(error.to_string()),
        None => Err("session is busy".to_owned()),
    }
}

/// Draw interleaved native RGB when `photometric` is 1.
///
/// Every other code returns unavailable and does not draw, blit or publish.
/// There is no pixel getter and no colour threshold.
#[wasm_bindgen(js_name = publishCpuColor)]
pub fn publish_cpu_color(photometric: u32) -> Result<(), String> {
    publish_after(
        move |session| {
            session
                .select_supported_color(photometric)
                .map_err(|error| error.to_string())?;
            stage_color(session)
        },
        true,
    )
    .map(|_| ())
}

/// Draw the video route's own converted interleaved RGB, the coordinator
/// amendment of 2026-11-15.
///
/// The committed samples are `map_video_planes`' output. No second colour
/// conversion runs and the final byte sink is the only clip, so a matrix
/// rounding overshoot past 255 displays as 255 while the cached and readout
/// values stay above it. The converted shade is remembered, so a later
/// interaction, settle, source replacement or resize draws the same route.
///
/// True means a physical blit and native acceptance completed. False means
/// no new publication, the no-committed-frame case the coordinator library
/// grant of 2026-11-17 names, which `stage_converted` answers from the
/// existing `Session::last_meta` before any draw. The presentation handler
/// requires this boolean, and an older supplied module that returns
/// `undefined` is a named code 0 publication error on the shell side. The
/// image publishers keep their unit-return API. Its worker also has a
/// stamped form for an explicitly qualified export.
///
/// The video-worker build carries this export. The render and decode
/// modules do not compile the export itself, while `CpuShade::Converted`,
/// the shared draw dispatch and the converted raster entry are compiled by
/// every build that shares the seam, so their measured module deltas are
/// reported separately and no zero shared cost is inferred from this
/// export's gate, D8.
///
/// A refused draw publishes nothing and keeps the last visible frame, the
/// same transaction [`publishCpuColor`] has.
#[cfg(feature = "video-worker")]
#[wasm_bindgen(js_name = publishCpuConvertedRgb)]
pub fn publish_cpu_converted_rgb() -> Result<bool, String> {
    publish_after(stage_converted, true)
}

/// Draw the remembered shade at the reduced extent and publish kind 6.
///
/// The event keeps the refining flag. This call does not accept the
/// presentation, so the generation stays unsettled until a full settle.
/// A failed blit publishes nothing.
#[wasm_bindgen(js_name = publishCpuInteraction)]
pub fn publish_cpu_interaction() -> Result<(), String> {
    publish_after(stage_interaction, false).map(|_| ())
}

/// The remote image worker uses this form to advance its capture stamp
/// only after an actual blit. The other image publishers keep their API.
/// Modes 0, 1 and 2 are grayscale, interleaved RGB and a grayscale
/// interaction preview. A refused or idle draw advances no stamp.
#[wasm_bindgen(js_name = publishCpuStamped)]
pub fn publish_cpu_stamped(mode: u32) -> Result<bool, String> {
    match mode {
        0 => publish_after(stage_committed, true),
        1 => publish_after(
            |session| {
                session
                    .select_supported_color(1)
                    .map_err(|error| error.to_string())?;
                stage_color(session)
            },
            true,
        ),
        2 => publish_after(stage_interaction, false),
        _ => Err("unknown cpu publication mode".to_owned()),
    }
}

fn publish_after(
    stage: impl FnOnce(&mut crate::session::Session) -> Result<Option<StagedFrame>, String>,
    accept: bool,
) -> Result<bool, String> {
    let staged = match with_session(stage) {
        Some(Ok(Some(staged))) => staged,
        Some(Ok(None)) => return Ok(false),
        Some(Err(error)) => return Err(error),
        None => return Err("session is busy".to_owned()),
    };
    match with_session(|session| {
        if accept {
            accept_staged(session, &staged)
        } else {
            publish_staged(session, &staged)
        }
    }) {
        Some(result) => result.map(|_| true),
        None => Err("session is busy".to_owned()),
    }
}

fn store_canvas(canvas: OffscreenCanvas, extent: [u32; 2]) -> Result<(), String> {
    let publication = match retain_publication(&canvas, extent) {
        Ok(publication) => publication,
        Err(error) => {
            restore_canvas(canvas);
            return Err(error);
        }
    };
    CPU_CANVAS.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            restore_canvas(canvas);
            return Err("cpu canvas is busy".to_owned());
        };
        slot.canvas = Some(canvas);
        slot.publication = Some(publication);
        Ok(())
    })
}

fn canvas_is_bound() -> Result<(), String> {
    CPU_CANVAS.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return Err("cpu canvas is busy".to_owned());
        };
        if slot.canvas.is_none() {
            Err("no cpu canvas is bound".to_owned())
        } else {
            Ok(())
        }
    })
}

/// True when the displayed bitmap and the bound extent already have `device`.
///
/// Skipping the width and height assignment is what keeps a repeated resize
/// from clearing a settled frame.
fn bitmap_matches(device: [u32; 2]) -> Result<bool, String> {
    CPU_CANVAS.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return Err("cpu canvas is busy".to_owned());
        };
        let Some(canvas) = slot.canvas.as_ref() else {
            return Err("no cpu canvas is bound".to_owned());
        };
        let Some(publication) = slot.publication.as_ref() else {
            return Ok(false);
        };
        Ok(publication.extent == device
            && canvas.width() == device[0]
            && canvas.height() == device[1])
    })
}

fn take_canvas() -> Result<OffscreenCanvas, String> {
    CPU_CANVAS.with(|slot| {
        let Ok(mut slot) = slot.try_borrow_mut() else {
            return Err("cpu canvas is busy".to_owned());
        };
        slot.canvas
            .take()
            .ok_or_else(|| "no cpu canvas is bound".to_owned())
    })
}

fn restore_canvas(canvas: OffscreenCanvas) {
    CPU_CANVAS.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut() {
            slot.canvas = Some(canvas);
        }
    });
}

fn retain_publication(canvas: &OffscreenCanvas, extent: [u32; 2]) -> Result<Publication, String> {
    if extent[0] == 0 || extent[1] == 0 {
        return Err("cpu canvas extent is zero".to_owned());
    }
    let context_value = canvas
        .get_context("2d")
        .map_err(js_error)?
        .ok_or_else(|| "cpu canvas has no 2d context".to_owned())?;
    let context: OffscreenCanvasRenderingContext2d = context_value
        .dyn_into()
        .map_err(|_| "cpu canvas context is not an OffscreenCanvas 2d context".to_owned())?;
    Ok(Publication { context, extent })
}

fn stage_committed(session: &mut crate::session::Session) -> Result<Option<StagedFrame>, String> {
    let drawn = session
        .draw_committed_mono()
        .map_err(|error| error.to_string())?;
    stage_drawn(session, drawn)
}

fn stage_color(session: &mut crate::session::Session) -> Result<Option<StagedFrame>, String> {
    let drawn = session
        .draw_committed_rgb()
        .map_err(|error| error.to_string())?;
    stage_drawn(session, drawn)
}

/// The video route's own presentation, the coordinator amendment of
/// 2026-11-15: the committed samples are already converted display RGB, and
/// the final byte sink is the only clip.
///
/// The committed-frame guard is the existing `Session::last_meta` read, the
/// no-frame check the coordinator library grant names: with no committed
/// frame the session draws nothing, no blit runs and nothing is accepted,
/// so the call returns false and the physical bitmap stays exactly as it
/// was. A draw whose own bytes are written but whose acceptance loses a
/// generation race still goes through the blit and the accept, so a false
/// means no new publication and a true means the blit ran and the native
/// acceptance completed.
#[cfg(feature = "video-worker")]
fn stage_converted(session: &mut crate::session::Session) -> Result<Option<StagedFrame>, String> {
    if session.last_meta().is_none() {
        return Ok(None);
    }
    let drawn = session
        .draw_committed_video()
        .map_err(|error| error.to_string())?;
    stage_drawn(session, drawn)
}

fn stage_interaction(session: &mut crate::session::Session) -> Result<Option<StagedFrame>, String> {
    let drawn = session
        .draw_interaction()
        .map_err(|error| error.to_string())?;
    stage_drawn(session, drawn)
}

fn stage_drawn(
    session: &mut crate::session::Session,
    drawn: RasterResult,
) -> Result<Option<StagedFrame>, String> {
    if !drawn.wrote {
        return Ok(None);
    }
    session
        .defer_cpu_presentation()
        .map_err(|error| error.to_string())?;
    blit_presented(session)?;
    Ok(Some(StagedFrame {
        extent: drawn.extent,
        generation: drawn.generation,
    }))
}

/// Blit the presented frame without copying it first.
///
/// The `ImageData` is built over a `Uint8ClampedArray` view of the presented
/// frame's own bytes in WebAssembly linear memory, used for one
/// `putImageData`, and dropped. It is never retained: the only
/// `putImageData` in this module runs here, immediately after the draw, so
/// nothing can re-blit a frame the buffer no longer holds.
///
/// The view is rebuilt from the current `WebAssembly.Memory.buffer` on every
/// call, never cached, because a memory growth detaches the previous buffer.
/// The draw and the defer have already returned, and nothing on the Rust
/// side allocates between reading the frame's address and the blit, so the
/// buffer cannot grow in between and the view cannot detach.
///
/// The `Uint8ClampedArray` constructor with a buffer, an offset and a length
/// is a view, not a copy. `js_sys::Uint8ClampedArray::view` would be the
/// other way to make one and is `unsafe`, which this crate forbids outside
/// `ring.rs` and `cast.rs`, so the safe constructor is the one used here.
fn blit_presented(session: &crate::session::Session) -> Result<(), String> {
    let extent = session.cpu_device().map_err(|error| error.to_string())?;
    let frame = session.presented_frame();
    let expected = extent[0]
        .checked_mul(extent[1])
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "cpu canvas extent overflows".to_owned())?;
    if usize::try_from(expected).ok() != Some(frame.len()) {
        return Err("cpu frame length disagrees with the device extent".to_owned());
    }
    let len = u32::try_from(frame.len())
        .map_err(|_| "cpu frame does not fit the image data".to_owned())?;
    let offset = u32::try_from(frame.as_ptr().addr())
        .map_err(|_| "cpu frame address does not fit a memory offset".to_owned())?;
    let buffer =
        Reflect::get(&wasm_bindgen::memory(), &JsValue::from_str("buffer")).map_err(js_error)?;
    let view = Uint8ClampedArray::new_with_byte_offset_and_length(&buffer, offset, len);
    let image = ImageData::new_with_js_u8_clamped_array_and_sh(&view, extent[0], extent[1])
        .map_err(js_error)?;
    CPU_CANVAS.with(|slot| {
        let Ok(slot) = slot.try_borrow() else {
            return Err("cpu canvas is busy".to_owned());
        };
        let Some(publication) = slot.publication.as_ref() else {
            return Err("no cpu canvas is bound".to_owned());
        };
        if publication.extent != extent {
            return Err("cpu frame extent disagrees with the bound canvas".to_owned());
        }
        // The `web_sys_unstable_apis` cfg, which the wasm-video build sets,
        // resolves `put_image_data` to the integer form. The render build
        // compiles the float form it has always compiled. The origin is
        // zero either way.
        #[cfg(not(web_sys_unstable_apis))]
        let blitted = publication
            .context
            .put_image_data(&image, 0.0, 0.0)
            .map_err(js_error);
        #[cfg(web_sys_unstable_apis)]
        let blitted = publication
            .context
            .put_image_data(&image, 0, 0)
            .map_err(js_error);
        blitted
    })
}

fn accept_staged(
    session: &mut crate::session::Session,
    staged: &StagedFrame,
) -> Result<(), String> {
    if session.viewport().generation() != staged.generation {
        return Err("a newer frame is current, so the staged blit was not accepted".to_owned());
    }
    session
        .accept_cpu_presentation()
        .map_err(|error| error.to_string())?;
    let _seq = session.publish_cpu_frame(staged.extent);
    Ok(())
}

/// Publish kind 6 without clearing refining or recording settlement.
fn publish_staged(
    session: &mut crate::session::Session,
    staged: &StagedFrame,
) -> Result<(), String> {
    if session.viewport().generation() != staged.generation {
        return Err("a newer frame is current, so the staged blit was not accepted".to_owned());
    }
    let _seq = session.publish_cpu_frame(staged.extent);
    Ok(())
}

fn js_error(error: JsValue) -> String {
    error
        .as_string()
        .unwrap_or_else(|| "canvas blit failed".to_owned())
}
