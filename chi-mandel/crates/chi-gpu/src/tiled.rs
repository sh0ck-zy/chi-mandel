//! Batched tile rendering: one compute pass, one submit, one readback,
//! computing exactly the tiles the planner selected.

use crate::context::{GpuContext, GpuError};
use chi_core::{PixelStatus, ResolvedViewport, ScientificField, TileBounds};
use chi_telemetry::GpuPhaseTiming;
use std::time::Instant;
use wgpu::util::DeviceExt;

const WORKGROUP: u32 = 16;
/// Dynamic-offset uniform stride; must satisfy the adapter's
/// min_uniform_buffer_offset_alignment (256 covers all desktop GPUs).
const PARAMS_STRIDE: usize = 256;

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TileParams {
    origin_re: f32,
    origin_im: f32,
    dx: f32,
    dy: f32,
    frame_width: u32,
    max_iterations: u32,
    tile_x: u32,
    tile_y: u32,
    tile_w: u32,
    tile_h: u32,
    _pad0: u32,
    _pad1: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PixelOut {
    iteration: u32,
    smooth: f32,
    status: u32,
    _pad: u32,
}

/// Render only `tiles` into a frame-sized scientific field.
///
/// Pixels not covered by any tile keep `PixelStatus::Unresolved`: the
/// caller (executor) is responsible for covering the frame.
pub fn render_tiles_f32(
    gpu: &GpuContext,
    viewport: &ResolvedViewport,
    tiles: &[TileBounds],
    max_iterations: u32,
    into: &mut ScientificField,
) -> Result<GpuPhaseTiming, GpuError> {
    if tiles.is_empty() {
        return Ok(GpuPhaseTiming::default());
    }
    let start = Instant::now();
    let device = &gpu.device;

    let pixel_count = u64::from(viewport.pixel_width) * u64::from(viewport.pixel_height);
    let output_size = pixel_count * std::mem::size_of::<PixelOut>() as u64;
    if output_size > 512 * 1024 * 1024 {
        return Err(GpuError::TooLarge(pixel_count));
    }

    let origin_re = (viewport.center_re - viewport.width / 2.0) as f32;
    let origin_im = (viewport.center_im + viewport.height / 2.0) as f32;

    let mut params_bytes = vec![0u8; tiles.len() * PARAMS_STRIDE];
    for (i, bounds) in tiles.iter().enumerate() {
        let p = TileParams {
            origin_re,
            origin_im,
            dx: viewport.dx as f32,
            dy: viewport.dy as f32,
            frame_width: viewport.pixel_width,
            max_iterations,
            tile_x: bounds.pixel_x,
            tile_y: bounds.pixel_y,
            tile_w: bounds.width,
            tile_h: bounds.height,
            _pad0: 0,
            _pad1: 0,
        };
        params_bytes[i * PARAMS_STRIDE..i * PARAMS_STRIDE + std::mem::size_of::<TileParams>()]
            .copy_from_slice(bytemuck::bytes_of(&p));
    }

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("escape_time_tiled"),
        source: wgpu::ShaderSource::Wgsl(
            include_str!("../../../shaders/escape_time_tiled.wgsl").into(),
        ),
    });

    let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("escape_time_tiled"),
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
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("escape_time_tiled"),
        bind_group_layouts: &[Some(&bind_layout)],
        immediate_size: 0,
    });

    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("escape_time_tiled"),
        layout: Some(&pipeline_layout),
        module: &shader,
        entry_point: Some("escape_time_tile"),
        compilation_options: Default::default(),
        cache: None,
    });

    let params_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("tile-params"),
        contents: &params_bytes,
        usage: wgpu::BufferUsages::UNIFORM,
    });

    let output_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tile-results"),
        size: output_size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });

    let staging_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tile-staging"),
        size: output_size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("escape_time_tiled"),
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
                resource: output_buffer.as_entire_binding(),
            },
        ],
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("tile-render"),
    });
    {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("escape_time_tiled"),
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
