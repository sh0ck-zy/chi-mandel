//! Coverage consistency check: leaf tiles must cover the frame exactly
//! once (v0.2 WP1 acceptance).

use chi_core::TileBounds;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CoverageError {
    #[error("tile ({x},{y}) {w}x{h} exceeds frame {fw}x{fh}")]
    OutOfBounds {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        fw: u32,
        fh: u32,
    },
    #[error("pixel ({x},{y}) covered {count} times")]
    WrongMultiplicity { x: u32, y: u32, count: u32 },
}

/// Verify that `leaves` tile a `width x height` frame exactly once.
pub fn check_coverage(
    leaves: impl IntoIterator<Item = TileBounds>,
    width: u32,
    height: u32,
) -> Result<(), CoverageError> {
    let mut counts = vec![0u32; width as usize * height as usize];
    for bounds in leaves {
        if bounds.pixel_x + bounds.width > width || bounds.pixel_y + bounds.height > height {
            return Err(CoverageError::OutOfBounds {
                x: bounds.pixel_x,
                y: bounds.pixel_y,
                w: bounds.width,
                h: bounds.height,
                fw: width,
                fh: height,
            });
        }
        for ly in 0..bounds.height {
            let row = (bounds.pixel_y + ly) as usize * width as usize;
            for lx in 0..bounds.width {
                counts[row + (bounds.pixel_x + lx) as usize] += 1;
            }
        }
    }
    for (i, count) in counts.iter().enumerate() {
        if *count != 1 {
            return Err(CoverageError::WrongMultiplicity {
                x: (i % width as usize) as u32,
                y: (i / width as usize) as u32,
                count: *count,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(x: u32, y: u32, w: u32, h: u32) -> TileBounds {
        TileBounds {
            pixel_x: x,
            pixel_y: y,
            width: w,
            height: h,
        }
    }

    #[test]
    fn exact_partition_passes() {
        let leaves = [tile(0, 0, 2, 2), tile(2, 0, 2, 2), tile(0, 2, 4, 2)];
        assert_eq!(check_coverage(leaves, 4, 4), Ok(()));
    }

    #[test]
    fn gap_is_detected() {
        let leaves = [tile(0, 0, 2, 4)];
        assert!(matches!(
            check_coverage(leaves, 4, 4),
            Err(CoverageError::WrongMultiplicity { count: 0, .. })
        ));
    }

    #[test]
    fn overlap_is_detected() {
        let leaves = [tile(0, 0, 4, 4), tile(0, 0, 1, 1)];
        assert!(matches!(
            check_coverage(leaves, 4, 4),
            Err(CoverageError::WrongMultiplicity { count: 2, .. })
        ));
    }

    #[test]
    fn out_of_bounds_is_detected() {
        let leaves = [tile(2, 2, 4, 4)];
        assert!(matches!(
            check_coverage(leaves, 4, 4),
            Err(CoverageError::OutOfBounds { .. })
        ));
    }
}
