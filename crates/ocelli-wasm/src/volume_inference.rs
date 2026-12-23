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
    use ocelli_render::{DeviceIdentity, DeviceState, GpuContext, RenderGraph};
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
        use_context: impl FnOnce(&RenderGraph, &GpuContext) -> Result<T, &'static str>,
    ) -> Result<T, JsValue> {
        crate::canvas::with_volume_graph(viewport, |graph, context, _, _| {
            let result = if !context.supports_compute() || context.device().as_webgpu().is_none() {
                Err(UNAVAILABLE)
            } else if context.state() != DeviceState::Live {
                Err(STALE)
            } else {
                use_context(graph, context)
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
        on_device(viewport, |_, context| {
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
        on_device(viewport, |graph, context| {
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

    #[wasm_bindgen(js_name = volumeGpuInferenceDevice)]
    pub fn volume_gpu_inference_device(
        viewport: u32,
        generation: u32,
        input: &VolumeGpuTensor,
        output: &VolumeGpuTensor,
    ) -> Result<JsValue, JsValue> {
        on_device(viewport, |_, context| {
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
