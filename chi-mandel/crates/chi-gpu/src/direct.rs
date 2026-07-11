//! Direct f32 escape-time rendering on the GPU: one thread per pixel.

use crate::context::{GpuContext, GpuError};
use chi_core::{PixelStatus, ResolvedViewport, ScientificField};
use std::time::Instant;
use wgpu::util::DeviceExt;

const WORKGROUP_X: u32 = 16;
const WORKGROUP_Y: u32 = 16;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    origin_re: f32,
    origin_im: f32,
    dx: f32,
    dy: f32,
    width: u32,
    height: u32,
    max_iterations: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PixelOut {
    iteration: u32,
    smooth: f32,
    status: u32,
    _pad: u32,
}

/// Timing breakdown for one GPU render, in milliseconds.
#[derive(Debug, Clone, Copy, Default)]
pub struct DirectGpuTiming {
    pub encode_ms: f64,
    /// Submit-to-map-complete wall time: includes GPU execution and readback.
    pub execute_readback_ms: f64,
}

impl DirectGpuTiming {
    pub fn phases(&self) -> chi_telemetry::GpuPhaseTiming {
        chi_telemetry::GpuPhaseTiming {
            encode_ms: self.encode_ms,
            wait_ms: self.execute_readback_ms,
            readback_ms: 0.0,
            dispatches: 1,
            batches: 1,
        }
    }
}

/// Render the viewport with direct f32 escape iteration on the GPU.
///
/// The scientific buffers are read back to the CPU. f32 precision limits
/// this path to shallow and moderate zooms; the caller (later, the
/// planner) is responsible for choosing it only when appropriate.
pub fn render_direct_f32(
    gpu: &GpuContext,
    viewport: &ResolvedViewport,
    max_iterations: u32,
) -> Result<(ScientificField, DirectGpuTiming), GpuError> {
    let pixel_count = u64::from(viewport.pixel_width) * u64::from(viewport.pixel_height);
    let output_size = pixel_count * std::mem::size_of::<PixelOut>() as u64;
    if output_size > 512 * 1024 * 1024 {
        return Err(GpuError::TooLarge(pixel_count));
    }

    let start = Instant::now();
    let device = &gpu.device;

    // Complex coordinate of the top-left image corner (pixel grid origin).
    let params = Params {
        origin_re: (viewport.center_re - viewport.width / 2.0) as f32,
        origin_im: (viewport.center_im + viewport.height / 2.0) as f32,
        dx: viewport.dx as f32,
        dy: viewport.dy as f32,
        width: viewport.pixel_width,
        height: viewport.pixel_height,
        max_iterations,
        _pad: 0,
    };

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("escape_time"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/escape_time.wgsl").into()),
    });

    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("escape_time"),
        layout: None,
        module: &shader,
        entry_point: Some("escape_time"),
        compilation_options: Default::default(),
        cache: None,
    });

    let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("params"),
        contents: bytemuck::bytes_of(&params),
        usage: wgpu::BufferUsages::UNIFORM,
    });

    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("results"),
        size: output_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });

    let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("staging"),
        size: output_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("escape_time"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: params_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output_buffer.as_entire_binding(),
            },
        ],
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("render"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("escape_time"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.dispatch_workgroups(
            viewport.pixel_width.div_ceil(WORKGROUP_X),
            viewport.pixel_height.div_ceil(WORKGROUP_Y),
            1,
        );
    }
    encoder.copy_buffer_to_buffer(&output_buffer, 0, &staging_buffer, 0, output_size);

    let encode_ms = start.elapsed().as_secs_f64() * 1e3;
    let submit_start = Instant::now();

    gpu.queue.submit(Some(encoder.finish()));

    let slice = staging_buffer.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        let _ = tx.send(result);
    });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| GpuError::Readback(format!("poll: {e:?}")))?;
    rx.recv()
        .map_err(|_| GpuError::Readback("map_async callback dropped".into()))?
        .map_err(|e| GpuError::Readback(e.to_string()))?;

    let data = slice
        .get_mapped_range()
        .map_err(|e| GpuError::Readback(e.to_string()))?;
    let pixels: &[PixelOut] = bytemuck::cast_slice(&data);

    let mut field =
        ScientificField::new(viewport.pixel_width, viewport.pixel_height, max_iterations);
    for (i, p) in pixels.iter().enumerate() {
        field.statuses[i] = match p.status {
            0 => PixelStatus::Escaped,
            1 => PixelStatus::InteriorCandidate,
            3 => PixelStatus::NumericalFailure,
            _ => PixelStatus::Unresolved,
        };
        field.iterations[i] = p.iteration;
        field.smooth[i] = p.smooth;
    }
    drop(data);
    staging_buffer.unmap();

    let timing = DirectGpuTiming {
        encode_ms,
        execute_readback_ms: submit_start.elapsed().as_secs_f64() * 1e3,
    };
    Ok((field, timing))
}
