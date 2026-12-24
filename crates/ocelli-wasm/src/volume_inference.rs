//! Worker-local ONNX GPU tensor leases. Shapes cross the wasm boundary,
//! while wgpu retains the buffers and the JavaScript provider borrows handles.

const STORAGE_ALIGNMENT: u64 = 16;
const MAX_RANK: usize = 8;

fn tensor_extent(shape: &[u32], binding_limit: u64) -> Option<(u64, u64)> {
    if shape.is_empty() || shape.len() > MAX_RANK {
        return None;
    }
    let bytes = shape.iter().try_fold(4_u64, |bytes, &dimension| {
        (dimension != 0)
            .then(|| bytes.checked_mul(u64::from(dimension)))
            .flatten()
    })?;
    let storage = bytes.checked_next_multiple_of(STORAGE_ALIGNMENT)?;
    (storage <= binding_limit).then_some((bytes, storage))
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use ocelli_render::ortho::PlaneStamp;
    use ocelli_render::{
        DeviceIdentity, DeviceState, GpuContext, RenderGraph, ResolvedAdapter, ViewportId,
    };
    use wasm_bindgen::prelude::*;

    const UNAVAILABLE: &str = "gpu-inference-unavailable";
    const STALE: &str = "gpu-inference-stale";
    const INVALID_TENSOR: &str = "gpu-inference-invalid-tensor";
    const TENSOR_USAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
        .union(wgpu::BufferUsages::COPY_SRC)
        .union(wgpu::BufferUsages::COPY_DST);

    #[wasm_bindgen]
    pub struct VolumeGpuTensor {
        buffer: wgpu::Buffer,
        owner: DeviceIdentity,
        viewport: u32,
        generation: u32,
        source: Option<u32>,
        shape: Box<[u32]>,
        logical_bytes: u64,
    }

    #[wasm_bindgen]
    impl VolumeGpuTensor {
        #[wasm_bindgen(getter)]
        pub fn shape(&self) -> Vec<u32> {
            self.shape.to_vec()
        }

        #[wasm_bindgen(getter, js_name = logicalBytes)]
        pub fn logical_bytes(&self) -> u64 {
            self.logical_bytes
        }

        /// This handle is borrowed in the private volume worker. The
        /// resource lifetime stays with the lease.
        #[wasm_bindgen(getter)]
        pub fn buffer(&self) -> Result<JsValue, JsValue> {
            self.buffer
                .as_webgpu()
                .map(|buffer| buffer.clone().into())
                .ok_or_else(|| JsValue::from_str(UNAVAILABLE))
        }
    }

    fn on_device<T>(
        viewport: u32,
        use_context: impl FnOnce(
            &mut RenderGraph,
            &GpuContext,
            &ResolvedAdapter,
            ViewportId,
        ) -> Result<T, &'static str>,
    ) -> Result<T, JsValue> {
        crate::canvas::with_volume_graph(viewport, |graph, context, adapter, id| {
            let result = if !context.supports_compute() || context.device().as_webgpu().is_none() {
                Err(UNAVAILABLE)
            } else if context.state() != DeviceState::Live {
                Err(STALE)
            } else {
                use_context(graph, context, adapter, id)
            };
            Ok(result)
        })
        .unwrap_or(Err(UNAVAILABLE))
        .map_err(JsValue::from_str)
    }

    fn create_tensor(
        context: &GpuContext,
        viewport: u32,
        generation: u32,
        source: Option<u32>,
        shape: &[u32],
    ) -> Result<VolumeGpuTensor, &'static str> {
        let limits = context.device().limits();
        let (logical_bytes, size) = super::tensor_extent(
            shape,
            limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size),
        )
        .ok_or(INVALID_TENSOR)?;
        let buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("Ocelli volume inference tensor"),
            size,
            usage: TENSOR_USAGE,
            mapped_at_creation: false,
        });
        Ok(VolumeGpuTensor {
            buffer,
            owner: context.device_identity(),
            viewport,
            generation,
            source,
            shape: shape.into(),
            logical_bytes,
        })
    }

    #[wasm_bindgen(js_name = prepareVolumeGpuTensor)]
    pub fn prepare_volume_gpu_tensor(
        viewport: u32,
        generation: u32,
        shape: &[u32],
    ) -> Result<VolumeGpuTensor, JsValue> {
        on_device(viewport, |_, context, _, _| {
            create_tensor(context, viewport, generation, None, shape)
        })
    }

    #[wasm_bindgen(js_name = packVolumeGpuTensor)]
    pub fn pack_volume_gpu_tensor(
        viewport: u32,
        generation: u32,
        source: u32,
        origin: &[u32],
        extent: &[u32],
    ) -> Result<VolumeGpuTensor, JsValue> {
        on_device(viewport, |graph, context, _, _| {
            let origin = origin.try_into().map_err(|_| INVALID_TENSOR)?;
            let extent: [u32; 3] = extent.try_into().map_err(|_| INVALID_TENSOR)?;
            let [width, height, depth] = extent;
            let lease = create_tensor(
                context,
                viewport,
                generation,
                Some(source),
                &[1, 1, depth, height, width],
            )?;
            crate::volume::inference::pack(
                graph,
                context,
                viewport,
                source,
                origin,
                extent,
                &lease.buffer,
            )?;
            Ok(lease)
        })
    }

    async fn on_prompt_device<T>(
        viewport: u32,
        use_context: impl FnOnce(
            &mut RenderGraph,
            &GpuContext,
            &ResolvedAdapter,
            ViewportId,
        ) -> Result<T, &'static str>,
    ) -> Result<T, JsValue> {
        let (result, validation, memory) = on_device(viewport, |graph, context, adapter, id| {
            let memory = context
                .device()
                .push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let validation = context
                .device()
                .push_error_scope(wgpu::ErrorFilter::Validation);
            let result = use_context(graph, context, adapter, id);
            Ok((result, validation.pop(), memory.pop()))
        })?;
        let invalid = validation.await.is_some();
        let exhausted = memory.await.is_some();
        if invalid || exhausted {
            return Err(JsValue::from_str(INVALID_TENSOR));
        }
        result.map_err(JsValue::from_str)
    }

    fn prompt_stamp(
        graph: &RenderGraph,
        id: ViewportId,
        index: u32,
    ) -> Result<PlaneStamp, &'static str> {
        if graph.held_slab(id).is_some() {
            return Err(STALE);
        }
        graph
            .held_plane(id)
            .filter(|stamp| {
                stamp.mode() == 0 && stamp.index().to_bits() == f64::from(index).to_bits()
            })
            .ok_or(STALE)
    }

    fn prompt_dispatch(
        context: &GpuContext,
        [width, height, depth]: [u32; 3],
        propagate: bool,
    ) -> Result<[u32; 3], &'static str> {
        let limits = context.device().limits();
        let layers = if propagate { depth } else { 1 };
        let dispatch = [width.div_ceil(8), height.div_ceil(8), layers];
        if width == 0
            || height == 0
            || depth == 0
            || width.max(height) > limits.max_texture_dimension_2d
            || layers > limits.max_texture_array_layers
            || dispatch
                .iter()
                .any(|&groups| groups > limits.max_compute_workgroups_per_dimension)
        {
            return Err(INVALID_TENSOR);
        }
        Ok(dispatch)
    }

    #[wasm_bindgen(js_name = preparePromptVolume)]
    pub async fn prepare_prompt_volume(
        viewport: u32,
        generation: u32,
        source: u32,
        index: u32,
        kind: u32,
        coordinates: Vec<u32>,
        propagate: bool,
    ) -> Result<js_sys::Array, JsValue> {
        on_prompt_device(viewport, |graph, context, adapter, id| {
            prompt_stamp(graph, id, index)?;
            let (dims, z) = crate::volume::inference::prompt_geometry(viewport, source, index)?;
            prompt_dispatch(context, dims, propagate)?;
            let [width, height, depth] = dims;
            let [x0, y0, x1, y1] = coordinates.as_slice() else {
                return Err(INVALID_TENSOR);
            };
            if kind > 1
                || (*x0).max(*x1) >= width
                || (*y0).max(*y1) >= height
                || (kind == 0 && (x0 != x1 || y0 != y1))
            {
                return Err(INVALID_TENSOR);
            }
            let shape = [1, 1, depth, height, width];
            let samples = create_tensor(context, viewport, generation, Some(source), &shape)?;
            let scores = create_tensor(context, viewport, generation, None, &shape)?;
            let prompt = create_tensor(context, viewport, generation, Some(source), &[1, 8])?;
            let lanes = [
                kind,
                *x0.min(x1),
                *y0.min(y1),
                z,
                *x0.max(x1),
                *y0.max(y1),
                z,
                u32::from(propagate),
            ];
            let mut encoded = [[0; 4]; 8];
            for (bytes, value) in encoded.iter_mut().zip(lanes) {
                let exact = u16::try_from(value).map_err(|_| INVALID_TENSOR)?;
                *bytes = f32::from(exact).to_le_bytes();
            }
            crate::volume::inference::pack_prompt_volume(
                graph,
                context,
                adapter,
                viewport,
                source,
                &samples.buffer,
            )?;
            context
                .queue()
                .write_buffer(&prompt.buffer, 0, encoded.as_flattened());
            Ok(js_sys::Array::of3(
                &samples.into(),
                &prompt.into(),
                &scores.into(),
            ))
        })
        .await
    }

    #[wasm_bindgen]
    pub struct PromptLabelmap {
        overlay: Option<ocelli_render::OrthoVolumeOverlay>,
        owner: DeviceIdentity,
        viewport: u32,
        generation: u32,
        source: u32,
        stamp: PlaneStamp,
        texture: wgpu::Texture,
        export_layout: Option<crate::volume::inference::ExportReadback>,
        seed: u32,
        propagate: bool,
        published: bool,
    }

    #[wasm_bindgen(js_name = preparePromptLabelmap)]
    pub async fn prepare_prompt_labelmap(
        viewport: u32,
        generation: u32,
        source: u32,
        index: u32,
        propagate: bool,
        scores: &VolumeGpuTensor,
    ) -> Result<PromptLabelmap, JsValue> {
        on_prompt_device(viewport, |graph, context, _, id| {
            let stamp = prompt_stamp(graph, id, index)?;
            let (dims, seed) = crate::volume::inference::prompt_geometry(viewport, source, index)?;
            let dispatch = prompt_dispatch(context, dims, propagate)?;
            let [width, height, depth] = dims;
            if scores.viewport != viewport
                || scores.generation != generation
                || !scores.owner.belongs_to(context)
            {
                return Err(STALE);
            }
            if scores.source.is_some() || scores.shape.as_ref() != [1, 1, depth, height, width] {
                return Err(INVALID_TENSOR);
            }
            let stack = crate::volume::inference::prompt_layers(viewport, source, seed, propagate)?;
            let device = context.device();
            let layers = dispatch[2];
            let mask = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ocelli prompted segmentation labelmap"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = mask.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
            let overlay = graph
                .prepare_ortho_volume_overlay(context, &mask, stack)
                .map_err(|_| INVALID_TENSOR)?;
            let params = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ocelli prompt labelmap extent"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let first_slice = if propagate { 0 } else { seed };
            let words = [width, height, first_slice, layers].map(u32::to_le_bytes);
            context
                .queue()
                .write_buffer(&params, 0, words.as_flattened());
            let pipeline = prompt_pipeline(context);
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ocelli prompt labelmap conversion"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: scores.buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: params.as_entire_binding(),
                    },
                ],
            });
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ocelli prompt labelmap conversion"),
            });
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bind, &[]);
                pass.dispatch_workgroups(dispatch[0], dispatch[1], dispatch[2]);
            }
            context.queue().submit([encoder.finish()]);
            Ok(PromptLabelmap {
                overlay: Some(overlay),
                owner: context.device_identity(),
                viewport,
                generation,
                source,
                stamp,
                texture: mask,
                export_layout: crate::volume::inference::ExportReadback::for_mask(
                    width,
                    height,
                    layers,
                    first_slice,
                    device.limits().max_buffer_size,
                )
                .ok(),
                seed,
                propagate,
                published: false,
            })
        })
        .await
    }

    fn prompt_pipeline(context: &GpuContext) -> wgpu::ComputePipeline {
        let device = context.device();
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ocelli prompt labelmap shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("volume_prompt.wgsl").into()),
        });
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("ocelli prompt labelmap conversion"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        })
    }

    #[wasm_bindgen(js_name = publishPromptLabelmap)]
    pub fn publish_prompt_labelmap(
        viewport: u32,
        generation: u32,
        candidate: &mut PromptLabelmap,
    ) -> Result<(), JsValue> {
        on_device(viewport, |graph, context, _, id| {
            if candidate.viewport != viewport
                || candidate.generation != generation
                || !candidate.owner.belongs_to(context)
                || !crate::volume::inference::is_held(viewport, candidate.source)
            {
                return Err(STALE);
            }
            let overlay = candidate.overlay.take().ok_or(STALE)?;
            graph
                .present_ortho_volume_overlay(context, id, candidate.stamp, overlay)
                .map_err(|_| STALE)?;
            candidate.published = true;
            Ok(())
        })
    }

    #[wasm_bindgen(js_name = exportPromptLabelmap)]
    pub async fn export_prompt_labelmap(
        viewport: u32,
        generation: u32,
        applied: &PromptLabelmap,
        fields: js_sys::Array,
        prompt: Box<[u32]>,
        created_seconds: u64,
    ) -> Result<Vec<u8>, JsValue> {
        use crate::volume::inference::{ExportProvenance, write_export};
        let provenance =
            ExportProvenance::read(&fields, &prompt, applied.propagate, created_seconds)
                .ok_or_else(|| JsValue::from_str("seg-export-provenance"))?;
        let current = |context: &GpuContext| {
            applied.published
                && applied.viewport == viewport
                && applied.generation == generation
                && applied.owner.belongs_to(context)
                && crate::volume::inference::is_held(viewport, applied.source)
        };
        let layout = applied
            .export_layout
            .ok_or_else(|| JsValue::from_str("seg-export-budget"))?;
        let buffer = on_device(viewport, |_, context, _, _| {
            if !current(context) {
                return Err(STALE);
            }
            let size = u64::try_from(layout.bytes).map_err(|_| "seg-export-budget")?;
            let device = context.device();
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ocelli prompted SEG readback"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            encoder.copy_texture_to_buffer(
                applied.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(layout.bytes_per_row),
                        rows_per_image: Some(layout.height),
                    },
                },
                wgpu::Extent3d {
                    width: layout.width,
                    height: layout.height,
                    depth_or_array_layers: layout.layers,
                },
            );
            context.queue().submit([encoder.finish()]);
            Ok(buffer)
        })?;
        let wait = js_sys::Promise::new(&mut |resolve, reject| {
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |outcome| {
                    let _result = if outcome.is_ok() {
                        resolve.call0(&JsValue::UNDEFINED)
                    } else {
                        reject.call1(
                            &JsValue::UNDEFINED,
                            &JsValue::from_str("prompt-export-readback"),
                        )
                    };
                });
        });
        wasm_bindgen_futures::JsFuture::from(wait).await?;
        let output = on_device(viewport, |_, context, _, _| {
            if !current(context) {
                return Err(STALE);
            }
            let mapped = buffer
                .slice(..)
                .get_mapped_range()
                .map_err(|_| "prompt-export-readback")?;
            write_export(
                viewport,
                applied.source,
                applied.seed,
                layout,
                &mapped,
                &provenance,
            )
        });
        buffer.unmap();
        output
    }

    #[wasm_bindgen(js_name = volumeGpuInferenceDevice)]
    pub fn volume_gpu_inference_device(
        viewport: u32,
        generation: u32,
        input: &VolumeGpuTensor,
        output: &VolumeGpuTensor,
    ) -> Result<JsValue, JsValue> {
        on_device(viewport, |_, context, _, _| {
            for lease in [input, output] {
                if lease.viewport != viewport
                    || lease.generation != generation
                    || !lease.owner.belongs_to(context)
                    || lease
                        .source
                        .is_some_and(|source| !crate::volume::inference::is_held(viewport, source))
                {
                    return Err(STALE);
                }
                if !lease.buffer.usage().contains(TENSOR_USAGE)
                    || super::tensor_extent(&lease.shape, lease.buffer.size()).is_none_or(
                        |(bytes, size)| bytes != lease.logical_bytes || size != lease.buffer.size(),
                    )
                {
                    return Err(INVALID_TENSOR);
                }
            }
            if input.buffer == output.buffer || output.source.is_some() {
                return Err(INVALID_TENSOR);
            }
            context
                .device()
                .as_webgpu()
                .map(|device| device.clone().into())
                .ok_or(UNAVAILABLE)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::tensor_extent;

    #[test]
    fn gpu_tensor_storage_has_a_checked_logical_extent() {
        assert_eq!(tensor_extent(&[2, 3], 32), Some((24, 32)));
        assert_eq!(tensor_extent(&[3, 2], 31), None);
        assert_eq!(tensor_extent(&[], 32), None);
        assert_eq!(tensor_extent(&[2, 0], 32), None);
        assert_eq!(tensor_extent(&[1; 9], 32), None);
        assert_eq!(tensor_extent(&[u32::MAX; 3], u64::MAX), None);
    }
}
