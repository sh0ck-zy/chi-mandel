// GPU perturbation kernel (plan §3.2, Milestone 6).
//
// The CPU computes one high-precision reference orbit Z_n; each thread
// iterates only its low-precision delta:
//
//     dz_{n+1} = 2 * Z_n * dz_n + dz_n^2 + dc,     dz_0 = 0
//     z_n      = Z_n + dz_n
//
// Escape when |z_n|^2 > 4. A pixel whose full value collapses relative
// to the reference (|z|^2 < GLITCH_RATIO * |Z|^2, Pauldelbrot's
// criterion) is marked UNRESOLVED (2), never silently colorized; the
// executor revalidates and falls back. NaN marks NUMERICAL FAILURE (3).
//
// dc is computed per pixel from the tile origin in units of the pixel
// scale, relative to the reference point at the viewport center.

struct TileParams {
    // Pixel offset of the reference point (viewport center) in frame
    // pixel coordinates.
    ref_px: f32,
    ref_py: f32,
    // Complex units per pixel.
    dx: f32,
    dy: f32,
    frame_width: u32,
    max_iterations: u32,
    orbit_len: u32,
    // 1 when the reference orbit itself escaped before max_iterations.
    ref_escaped: u32,
    tile_x: u32,
    tile_y: u32,
    tile_w: u32,
    tile_h: u32,
}

struct PixelOut {
    iteration: u32,
    smooth_nu: f32,
    status: u32,
    _pad: u32,
}

const GLITCH_RATIO: f32 = 1e-6;

@group(0) @binding(0) var<uniform> params: TileParams;
@group(0) @binding(1) var<storage, read> orbit: array<vec2<f32>>;
@group(0) @binding(2) var<storage, read_write> results: array<PixelOut>;

@compute @workgroup_size(16, 16)
fn perturb_tile(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.tile_w || gid.y >= params.tile_h) {
        return;
    }
    let px = params.tile_x + gid.x;
    let py = params.tile_y + gid.y;
    let idx = py * params.frame_width + px;

    // dc: offset of this pixel's center from the reference point.
    let dc_re = (f32(px) + 0.5 - params.ref_px) * params.dx;
    let dc_im = -((f32(py) + 0.5 - params.ref_py) * params.dy);

    var dzr = 0.0;
    var dzi = 0.0;

    var out: PixelOut;
    out.iteration = params.max_iterations;
    out.smooth_nu = 0.0;
    out.status = 1u; // interior candidate until proven otherwise
    out._pad = 0u;

    let last_orbit = params.orbit_len - 1u;

    for (var n = 1u; n <= params.max_iterations; n = n + 1u) {
        // dz_n from dz_{n-1} using Z_{n-1}.
        let z_prev = orbit[n - 1u];
        let t_re = 2.0 * (z_prev.x * dzr - z_prev.y * dzi) + (dzr * dzr - dzi * dzi) + dc_re;
        let t_im = 2.0 * (z_prev.x * dzi + z_prev.y * dzr) + (2.0 * dzr * dzi) + dc_im;
        dzr = t_re;
        dzi = t_im;

        if (n > last_orbit) {
            // Reference orbit ended before this pixel resolved. With an
            // escaped reference we cannot continue; mark unresolved.
            out.iteration = n;
            out.status = 2u;
            break;
        }

        let z_ref = orbit[n];
        let zr = z_ref.x + dzr;
        let zi = z_ref.y + dzi;
        let z_mag = zr * zr + zi * zi;

        if (z_mag != z_mag) {
            out.iteration = n;
            out.status = 3u;
            break;
        }
        if (z_mag > 4.0) {
            out.iteration = n;
            out.status = 0u;
            out.smooth_nu = f32(n) + 1.0 - log2(log(z_mag) * 0.5);
            break;
        }
        // Glitch: the full value collapsed relative to the reference;
        // the delta has absorbed catastrophic cancellation.
        let ref_mag = z_ref.x * z_ref.x + z_ref.y * z_ref.y;
        if (z_mag < GLITCH_RATIO * ref_mag) {
            out.iteration = n;
            out.status = 2u;
            break;
        }
    }

    results[idx] = out;
}
