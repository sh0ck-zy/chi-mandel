//! Batched perturbation rendering against an uploaded reference orbit.

use crate::context::{GpuContext, GpuError};
use chi_core::{PixelStatus, ResolvedViewport, ScientificField, TileBounds};
use chi_telemetry::GpuPhaseTiming;
use std::time::Instant;
use wgpu::util::DeviceExt;

const WORKGROUP: u32 = 16;
const PARAMS_STRIDE: usize = 256;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TileParams {
    ref_px: f32,
    ref_py: f32,
    dx: f32,
    dy: f32,
    frame_width: u32,
    max_iterations: u32,
    orbit_len: u32,
    ref_escaped: u32,
    tile_x: u32,
    tile_y: u32,
    tile_w: u32,
    tile_h: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PixelOut {
    iteration: u32,
    smooth: f32,
    status: u32,
    _pad: u32,
}

/// Render `tiles` by GPU perturbation against `orbit_f32` (the
/// reference orbit at the viewport center), writing into `into`.
///
/// Glitched pixels come back `Unresolved` and must be handled by the
/// caller's fallback policy — they are never silently colorized.
#[allow(clippy::too_many_arguments)]
pub fn render_tiles_perturbation(
    gpu: &GpuContext,
    viewport: &ResolvedViewport,
    tiles: &[TileBounds],
    orbit_f32: &[[f32; 2]],
    reference_escaped: bool,
    max_iterations: u32,
    reference_pixel: (f32, f32),
    into: &mut ScientificField,
) -> Result<GpuPhaseTiming, GpuError> {
    if tiles.is_empty() {
        return Ok(GpuPhaseTiming::default());
    }
    if orbit_f32.is_empty() {
        return Err(GpuError::Readback("empty reference orbit".into()));
    }
    let start = Instant::now();
    let device = &gpu.device;

    let pixel_count = u64::from(viewport.pixel_width) * u64::from(viewport.pixel_height);
    let output_size = pixel_count * std::mem::size_of::<PixelOut>() as u64;
    if output_size > 512 * 1024 * 1024 {
        return Err(GpuError::TooLarge(pixel_count));
    }

    let mut params_bytes = vec![0u8; tiles.len() * PARAMS_STRIDE];
    for (i, bounds) in tiles.iter().enumerate() {
        let p = TileParams {
            ref_px: reference_pixel.0,
            ref_py: reference_pixel.1,
            dx: viewport.dx as f32,
            dy: viewport.dy as f32,
            frame_width: viewport.pixel_width,
            max_iterations,
            orbit_len: orbit_f32.len() as u32,
            ref_escaped: u32::from(reference_escaped),
            tile_x: bounds.pixel_x,
            tile_y: bounds.pixel_y,
            tile_w: bounds.width,
            tile_h: bounds.height,
        };
        params_bytes[i * PARAMS_STRIDE..i * PARAMS_STRIDE + std::mem::size_of::<TileParams>()]
            .copy_from_slice(bytemuck::bytes_of(&p));
    }

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("perturbation"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../../../shaders/perturbation.wgsl").into()),
    });

    let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("perturbation"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: wgpu::BufferSize::new(
                        std::mem::size_of::<TileParams>() as u64
                    ),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("perturbation"),
        bind_group_layouts: &[Some(&bind_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("perturbation"),
        layout: Some(&pipeline_layout),
        module: &shader,
        entry_point: Some("perturb_tile"),
        compilation_options: Default::default(),
        cache: None,
    });

    let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("pert-params"),
        contents: &params_bytes,
        usage: wgpu::BufferUsages::UNIFORM,
    });

    let orbit_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("reference-orbit"),
        contents: bytemuck::cast_slice(orbit_f32),
        usage: wgpu::BufferUsages::STORAGE,
    });

    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pert-results"),
        size: output_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });

    let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("pert-staging"),
        size: output_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("perturbation"),
        layout: &bind_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &params_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(std::mem::size_of::<TileParams>() as u64),
                }),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: orbit_buffer.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: output_buffer.as_entire_binding(),
            },
        ],
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("perturbation"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("perturbation"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        for (i, bounds) in tiles.iter().enumerate() {
            pass.set_bind_group(0, &bind_group, &[(i * PARAMS_STRIDE) as u32]);
            pass.dispatch_workgroups(
                bounds.width.div_ceil(WORKGROUP),
                bounds.height.div_ceil(WORKGROUP),
                1,
            );
        }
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

    let wait_ms = submit_start.elapsed().as_secs_f64() * 1e3;
    let readback_start = Instant::now();
    let data = slice
        .get_mapped_range()
        .map_err(|e| GpuError::Readback(e.to_string()))?;
    let pixels: &[PixelOut] = bytemuck::cast_slice(&data);

    for bounds in tiles {
        for ly in 0..bounds.height {
            let py = bounds.pixel_y + ly;
            for lx in 0..bounds.width {
                let px = bounds.pixel_x + lx;
                let i = py as usize * viewport.pixel_width as usize + px as usize;
                let p = &pixels[i];
                into.statuses[i] = match p.status {
                    0 => PixelStatus::Escaped,
                    1 => PixelStatus::InteriorCandidate,
                    3 => PixelStatus::NumericalFailure,
                    _ => PixelStatus::Unresolved,
                };
                into.iterations[i] = p.iteration;
                into.smooth[i] = p.smooth;
            }
        }
    }
    drop(data);
    staging_buffer.unmap();

    Ok(GpuPhaseTiming {
        encode_ms,
        wait_ms,
        readback_ms: readback_start.elapsed().as_secs_f64() * 1e3,
        dispatches: tiles.len() as u32,
        batches: 1,
    })
}
