// Tiled f32 escape-time iteration: each dispatch covers one tile's
// pixels and writes into the frame-sized output buffer. Tiles are
// dispatched from a single compute pass using dynamic uniform offsets,
// so only planned tiles are computed.
//
// Status values mirror chi_core::PixelStatus.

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

struct PixelOut {
    iteration: u32,
    smooth_nu: f32,
    status: u32,
    _pad: u32,
}

@group(0) @binding(0) var<uniform> params: TileParams;
@group(0) @binding(1) var<storage, read_write> results: array<PixelOut>;

@compute @workgroup_size(16, 16)
fn escape_time_tile(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.tile_w || gid.y >= params.tile_h) {
        return;
    }
    let px = params.tile_x + gid.x;
    let py = params.tile_y + gid.y;
    let idx = py * params.frame_width + px;

    let c_re = params.origin_re + (f32(px) + 0.5) * params.dx;
    let c_im = params.origin_im - (f32(py) + 0.5) * params.dy;

    var x = 0.0;
    var y = 0.0;
    var out: PixelOut;
    out.iteration = params.max_iterations;
    out.smooth_nu = 0.0;
    out.status = 1u;
    out._pad = 0u;

    for (var n = 1u; n <= params.max_iterations; n = n + 1u) {
        let x2 = x * x;
        let y2 = y * y;
        let next_x = x2 - y2 + c_re;
        let next_y = 2.0 * x * y + c_im;
        x = next_x;
        y = next_y;

        let norm_sqr = x * x + y * y;
        if (norm_sqr != norm_sqr) {
            out.iteration = n;
            out.status = 3u;
            break;
        }
        if (norm_sqr > 4.0) {
            out.iteration = n;
            out.status = 0u;
            out.smooth_nu = f32(n) + 1.0 - log2(log(norm_sqr) * 0.5);
            break;
        }
    }

    results[idx] = out;
}
