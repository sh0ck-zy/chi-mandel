//! Viewport: the requested observation window.
//!
//! Deep coordinates are persisted as decimal strings, never as `f64`
//! (plan §5.3). `ResolvedViewport` is the lossy `f64` view used by the
//! shallow rendering paths; it is only valid while the pixel scale is
//! representable in `f64`.

use serde::{Deserialize, Serialize};

/// The requested observation window over the complex plane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Viewport {
    /// Center real coordinate as a decimal string.
    pub center_re: String,
    /// Center imaginary coordinate as a decimal string.
    pub center_im: String,
    /// Width of the viewport in complex units, as a decimal string.
    pub width: String,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

/// Error resolving a viewport into `f64` for the shallow paths.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ViewportError {
    #[error("invalid {field}: {message}")]
    InvalidCoordinate {
        field: &'static str,
        message: String,
    },
    #[error("viewport width must be positive, got {0}")]
    NonPositiveWidth(f64),
    #[error("pixel dimensions must be nonzero, got {width}x{height}")]
    ZeroPixels { width: u32, height: u32 },
}

/// Lossy `f64` view of a viewport, for shallow and moderate zooms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedViewport {
    pub center_re: f64,
    pub center_im: f64,
    /// Viewport width in complex units.
    pub width: f64,
    /// Derived height preserving square pixels: `width * ph / pw`.
    pub height: f64,
    /// Complex-plane step per pixel horizontally (`width / pixel_width`).
    pub dx: f64,
    /// Complex-plane step per pixel vertically (`height / pixel_height`).
    pub dy: f64,
    pub pixel_width: u32,
    pub pixel_height: u32,
}

impl Viewport {
    /// Resolve string coordinates into an `f64` view.
    pub fn resolve_f64(&self) -> Result<ResolvedViewport, ViewportError> {
        let parse = |field: &'static str, s: &str| -> Result<f64, ViewportError> {
            let trimmed = s.trim();
            let value: f64 = trimmed
                .parse()
                .map_err(|_| ViewportError::InvalidCoordinate {
                    field,
                    message: format!("cannot parse {trimmed:?} as a decimal number"),
                })?;
            if !value.is_finite() {
                return Err(ViewportError::InvalidCoordinate {
                    field,
                    message: format!("{trimmed:?} is not finite in f64"),
                });
            }
            Ok(value)
        };

        if self.pixel_width == 0 || self.pixel_height == 0 {
            return Err(ViewportError::ZeroPixels {
                width: self.pixel_width,
                height: self.pixel_height,
            });
        }

        let center_re = parse("center_re", &self.center_re)?;
        let center_im = parse("center_im", &self.center_im)?;
        let width = parse("width", &self.width)?;
        if width <= 0.0 {
            return Err(ViewportError::NonPositiveWidth(width));
        }

        let height = width * f64::from(self.pixel_height) / f64::from(self.pixel_width);
        Ok(ResolvedViewport {
            center_re,
            center_im,
            width,
            height,
            dx: width / f64::from(self.pixel_width),
            dy: height / f64::from(self.pixel_height),
            pixel_width: self.pixel_width,
            pixel_height: self.pixel_height,
        })
    }

    /// The default full-set view: center -0.5 + 0i, width 3.5.
    pub fn full_set(pixel_width: u32, pixel_height: u32) -> Self {
        Self {
            center_re: "-0.5".to_owned(),
            center_im: "0".to_owned(),
            width: "3.5".to_owned(),
            pixel_width,
            pixel_height,
        }
    }
}

impl ResolvedViewport {
    /// Build directly from `f64` center/width, for live interactive state
    /// (pan/zoom) that has not been persisted. Persisted viewports must
    /// go through [`Viewport`] decimal strings instead.
    pub fn from_center_f64(
        center_re: f64,
        center_im: f64,
        width: f64,
        pixel_width: u32,
        pixel_height: u32,
    ) -> Result<Self, ViewportError> {
        if pixel_width == 0 || pixel_height == 0 {
            return Err(ViewportError::ZeroPixels {
                width: pixel_width,
                height: pixel_height,
            });
        }
        if !(width > 0.0 && width.is_finite()) {
            return Err(ViewportError::NonPositiveWidth(width));
        }
        let height = width * f64::from(pixel_height) / f64::from(pixel_width);
        Ok(Self {
            center_re,
            center_im,
            width,
            height,
            dx: width / f64::from(pixel_width),
            dy: height / f64::from(pixel_height),
            pixel_width,
            pixel_height,
        })
    }

    /// Complex coordinate of the center of pixel `(px, py)`.
    ///
    /// Row 0 is the top of the image and maps to the largest imaginary
    /// part, so exported images have +im up.
    pub fn pixel_center(&self, px: u32, py: u32) -> (f64, f64) {
        let re =
            self.center_re + (f64::from(px) + 0.5 - f64::from(self.pixel_width) / 2.0) * self.dx;
        let im =
            self.center_im - (f64::from(py) + 0.5 - f64::from(self.pixel_height) / 2.0) * self.dy;
        (re, im)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_full_set_view() {
        let v = Viewport::full_set(700, 400)
            .resolve_f64()
            .expect("resolves");
        assert_eq!(v.center_re, -0.5);
        assert_eq!(v.center_im, 0.0);
        assert_eq!(v.width, 3.5);
        assert_eq!(v.height, 2.0);
        assert_eq!(v.dx, 0.005);
        assert_eq!(v.dy, 0.005);
    }

    #[test]
    fn aspect_ratio_preserves_square_pixels() {
        let v = Viewport::full_set(1920, 1080)
            .resolve_f64()
            .expect("resolves");
        assert!((v.dx - v.dy).abs() < 1e-15);
        assert!((v.height - v.width * 1080.0 / 1920.0).abs() < 1e-15);
    }

    #[test]
    fn viewport_corner_pixels_map_to_expected_coordinates() {
        // 4x4 grid centered on origin with width 4: pixels are 1x1 cells.
        let v = Viewport {
            center_re: "0".into(),
            center_im: "0".into(),
            width: "4".into(),
            pixel_width: 4,
            pixel_height: 4,
        }
        .resolve_f64()
        .expect("resolves");

        // Top-left pixel center: re = -2 + 0.5, im = +2 - 0.5.
        assert_eq!(v.pixel_center(0, 0), (-1.5, 1.5));
        // Bottom-right pixel center.
        assert_eq!(v.pixel_center(3, 3), (1.5, -1.5));
        // Center of grid straddles the origin.
        assert_eq!(v.pixel_center(1, 1), (-0.5, 0.5));
        assert_eq!(v.pixel_center(2, 2), (0.5, -0.5));
    }

    #[test]
    fn rejects_bad_inputs() {
        let mut v = Viewport::full_set(100, 100);
        v.width = "-1".into();
        assert_eq!(v.resolve_f64(), Err(ViewportError::NonPositiveWidth(-1.0)));

        let mut v = Viewport::full_set(100, 100);
        v.center_re = "not-a-number".into();
        assert!(matches!(
            v.resolve_f64(),
            Err(ViewportError::InvalidCoordinate {
                field: "center_re",
                ..
            })
        ));

        let v = Viewport::full_set(0, 100);
        assert!(matches!(
            v.resolve_f64(),
            Err(ViewportError::ZeroPixels { .. })
        ));
    }

    #[test]
    fn survives_serde_round_trip_as_strings() {
        let v = Viewport {
            center_re: "-0.74364388703715870475".into(),
            center_im: "0.13182590420533251642".into(),
            width: "0.00000000000001".into(),
            pixel_width: 1920,
            pixel_height: 1080,
        };
        let json = serde_json::to_string(&v).expect("serializes");
        let back: Viewport = serde_json::from_str(&json).expect("deserializes");
        // Decimal strings must survive byte-for-byte: no f64 round trip.
        assert_eq!(back, v);
    }
}
