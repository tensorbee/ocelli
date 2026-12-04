//! One presentation surface for a browser WebGL2 volume worker.
//!
//! Each cell renders at its own origin. A second pass places the completed
//! cells in disjoint rectangles of the surface in the same command buffer.
//! The worker publishes those rectangles immediately after presentation.

use crate::gpu::{GpuContext, SurfaceError};
use crate::graph::ViewportId;
use crate::probe::ResolvedAdapter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

struct Cell {
    row: ViewportId,
    rect: Rect,
    color: wgpu::TextureView,
    source: wgpu::BindGroup,
}

pub(crate) struct VolumeSurface {
    surface: wgpu::Surface<'static>,
    extent: (u32, u32),
    format: wgpu::TextureFormat,
    cells: Vec<Option<Cell>>,
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl VolumeSurface {
    pub(crate) fn new(
        ctx: &GpuContext,
        surface: wgpu::Surface<'static>,
        format: wgpu::TextureFormat,
        capacity: usize,
    ) -> Self {
        let device = ctx.device();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ocelli volume surface cell"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ocelli volume surface layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli volume surface shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("volume_surface.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ocelli volume surface composition"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let mut cells = Vec::with_capacity(capacity);
        cells.resize_with(capacity, || None);
        Self {
            surface,
            extent: (1, 1),
            format,
            cells,
            layout,
            pipeline,
        }
    }

    pub(crate) fn update(
        &mut self,
        ctx: &GpuContext,
        adapter: &ResolvedAdapter,
        index: usize,
        row: ViewportId,
        size: (u32, u32),
    ) -> Result<(), SurfaceError> {
        if let Some(cell) = self
            .cells
            .get_mut(index)
            .and_then(Option::as_mut)
            .filter(|cell| (cell.rect.width, cell.rect.height) == size)
        {
            cell.row = row;
            return Ok(());
        }
        let mut sizes: Vec<_> = self
            .cells
            .iter()
            .map(|cell| {
                cell.as_ref()
                    .map(|cell| (cell.rect.width, cell.rect.height))
            })
            .collect();
        *sizes.get_mut(index).ok_or(SurfaceError::NotAttached)? = Some(size);
        let max = ctx.device().limits().max_texture_dimension_2d;
        let (extent, rectangles) = pack(&sizes, max)?;
        let rect = rectangles
            .get(index)
            .copied()
            .flatten()
            .ok_or(SurfaceError::NotAttached)?;
        let cell = self.cells.get_mut(index).ok_or(SurfaceError::NotAttached)?;
        if extent != self.extent {
            ctx.configure_volume_surface(&self.surface, adapter, extent)?;
            self.extent = extent;
        }
        let color = ctx
            .device()
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("ocelli volume surface cell"),
                size: wgpu::Extent3d {
                    width: rect.width,
                    height: rect.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let source = ctx.device().create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ocelli volume surface colour"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&color),
            }],
        });
        *cell = Some(Cell {
            row,
            rect,
            color,
            source,
        });
        for (cell, updated) in self.cells.iter_mut().zip(rectangles) {
            if let (Some(cell), Some(updated)) = (cell, updated) {
                cell.rect = updated;
            }
        }
        Ok(())
    }

    pub(crate) fn row(&self, index: usize) -> Option<ViewportId> {
        self.cells.get(index)?.as_ref().map(|cell| cell.row)
    }

    pub(crate) fn cell_index(&self, row: ViewportId) -> Option<usize> {
        self.cells
            .iter()
            .position(|cell| cell.as_ref().is_some_and(|cell| cell.row == row))
    }

    pub(crate) fn color(&self, row: ViewportId) -> Option<&wgpu::TextureView> {
        self.cells
            .iter()
            .flatten()
            .find(|cell| cell.row == row)
            .map(|cell| &cell.color)
    }

    pub(crate) fn rect(&self, index: usize, drawn: &[bool]) -> Option<Rect> {
        let cell = self.cells.get(index)?.as_ref()?;
        row_drew(drawn, cell.row).then_some(cell.rect)
    }

    pub(crate) fn move_row(&mut self, from: ViewportId, to: ViewportId) {
        if let Some(cell) = self
            .cells
            .iter_mut()
            .flatten()
            .find(|cell| cell.row == from)
        {
            cell.row = to;
        }
    }

    pub(crate) fn remove_row(&mut self, row: ViewportId) {
        // The remaining rectangles still fit. Repack on the next changed
        // extent so removal needs no surface reconfigure.
        if let Some(cell) = self
            .cells
            .iter_mut()
            .find(|cell| cell.as_ref().is_some_and(|cell| cell.row == row))
        {
            *cell = None;
        }
    }

    pub(crate) fn acquire(&self) -> Option<wgpu::SurfaceTexture> {
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Some(texture),
            _ => None,
        }
    }

    pub(crate) fn compose(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::SurfaceTexture,
        drawn: &[bool],
    ) {
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ocelli volume surface presentation"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        for cell in self
            .cells
            .iter()
            .flatten()
            .filter(|cell| row_drew(drawn, cell.row))
        {
            let Rect {
                x,
                y,
                width,
                height,
            } = cell.rect;
            #[allow(
                clippy::cast_precision_loss,
                reason = "wgpu expresses viewport coordinates as f32 and the integer positions fit the WebGL2 device's texture extent"
            )]
            pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, width, height);
            pass.set_bind_group(0, &cell.source, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn row_drew(drawn: &[bool], row: ViewportId) -> bool {
    usize::try_from(row.0)
        .ok()
        .and_then(|index| drawn.get(index))
        .copied()
        .unwrap_or(false)
}

type Packing = ((u32, u32), Vec<Option<Rect>>);

fn pack(sizes: &[Option<(u32, u32)>], max: u32) -> Result<Packing, SurfaceError> {
    let mut order: Vec<_> = sizes
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(index, size)| size.map(|(width, height)| (index, width, height)))
        .collect();
    if order
        .iter()
        .any(|&(_, width, height)| width == 0 || height == 0)
    {
        return Err(SurfaceError::EmptyExtent);
    }
    if order
        .iter()
        .any(|&(_, width, height)| width > max || height > max)
    {
        return Err(SurfaceError::ExtentUnavailable);
    }
    order.sort_unstable_by_key(|&(index, width, height)| {
        (std::cmp::Reverse(height), std::cmp::Reverse(width), index)
    });
    let mut rectangles = vec![None; sizes.len()];
    let mut shelves: Vec<(u32, u32, u32)> = Vec::new();
    let mut used_height = 0;
    let mut used_width = 0;
    for (index, width, height) in order {
        let (x, y) = if let Some((y, _, right)) = shelves
            .iter_mut()
            // Each accepted placement keeps the shelf's right edge within max.
            .find(|(_, shelf_height, right)| height <= *shelf_height && width <= max - *right)
        {
            let x = *right;
            *right += width;
            (x, *y)
        } else {
            if height > max - used_height {
                return Err(SurfaceError::ExtentUnavailable);
            }
            let y = used_height;
            shelves.push((y, height, width));
            used_height += height;
            (0, y)
        };
        used_width = used_width.max(x + width);
        *rectangles.get_mut(index).ok_or(SurfaceError::NotAttached)? = Some(Rect {
            x,
            y,
            width,
            height,
        });
    }
    Ok(((used_width.max(1), used_height.max(1)), rectangles))
}

#[cfg(test)]
mod tests {
    use super::{Rect, pack};
    use crate::gpu::SurfaceError;

    #[test]
    fn every_admitted_cell_keeps_its_exact_extent_and_its_own_pixels() -> Result<(), SurfaceError> {
        let sizes = [Some((6, 4)), None, Some((4, 6)), Some((4, 4))];
        let ((width, height), rectangles) = pack(&sizes, 10)?;

        assert_eq!(rectangles.get(1), Some(&None));
        for (rectangle, size) in rectangles.iter().zip(sizes) {
            assert_eq!(rectangle.map(|rect| (rect.width, rect.height)), size);
            if let Some(rect) = rectangle {
                assert!(rect.x + rect.width <= width && rect.y + rect.height <= height);
            }
        }
        let intersects = |a: Rect, b: Rect| {
            a.x < b.x + b.width
                && b.x < a.x + a.width
                && a.y < b.y + b.height
                && b.y < a.y + a.height
        };
        for (index, a) in rectangles.iter().enumerate() {
            if let Some(a) = a {
                assert!(
                    rectangles
                        .iter()
                        .skip(index + 1)
                        .flatten()
                        .all(|b| !intersects(*a, *b))
                );
            }
        }
        Ok(())
    }

    #[test]
    fn two_maximum_width_cells_refuse_when_their_heights_do_not_fit() {
        let result = pack(&[Some((10, 6)), Some((10, 5))], 10);
        assert!(matches!(result, Err(SurfaceError::ExtentUnavailable)));
    }
}
