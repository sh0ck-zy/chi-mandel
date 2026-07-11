// Direct f32 escape-time iteration, one thread per pixel.
//
// Scientific output only: iteration count, smooth escape value, and an
// explicit status word. Colorization happens elsewhere.
//
// Status values mirror chi_core::PixelStatus:
//   0 = escaped, 1 = interior candidate, 2 = unresolved, 3 = numerical failure.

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

struct PixelOut {
    iteration: u32,
    smooth_nu: f32,
    status: u32,
    _pad: u32,
}

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> results: array<PixelOut>;

@compute @workgroup_size(16, 16)
fn escape_time(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }
    let idx = gid.y * params.width + gid.x;

    // Pixel center; row 0 is the top of the image (+im up).
    let c_re = params.origin_re + (f32(gid.x) + 0.5) * params.dx;
    let c_im = params.origin_im - (f32(gid.y) + 0.5) * params.dy;

    var x = 0.0;
    var y = 0.0;
    var out: PixelOut;
    out.iteration = params.max_iterations;
    out.smooth_nu = 0.0;
    out.status = 1u; // interior candidate until proven otherwise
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
            // NaN: numerical failure, never silently colorized.
            out.iteration = n;
            out.status = 3u;
            break;
        }
        if (norm_sqr > 4.0) {
            out.iteration = n;
            out.status = 0u;
            // nu = n + 1 - log2(ln |z|), with ln|z| = ln(norm_sqr) / 2.
            out.smooth_nu = f32(n) + 1.0 - log2(log(norm_sqr) * 0.5);
            break;
        }
    }

    results[idx] = out;
}
