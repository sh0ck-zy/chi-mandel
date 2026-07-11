//! Tile grid construction.

use chi_core::{TileBounds, TileDescriptor, TileId};

/// Partition a frame into a level-0 grid of `tile_size` x `tile_size`
/// tiles. Edge tiles are clipped to the frame.
pub fn base_grid(pixel_width: u32, pixel_height: u32, tile_size: u32) -> Vec<TileDescriptor> {
    let tile_size = tile_size.max(1);
    let mut tiles = Vec::new();
    for ty in 0..pixel_height.div_ceil(tile_size) {
        for tx in 0..pixel_width.div_ceil(tile_size) {
            let pixel_x = tx * tile_size;
            let pixel_y = ty * tile_size;
            tiles.push(TileDescriptor {
                id: TileId {
                    level: 0,
                    x: tx,
                    y: ty,
                },
                bounds: TileBounds {
                    pixel_x,
                    pixel_y,
                    width: (pixel_width - pixel_x).min(tile_size),
                    height: (pixel_height - pixel_y).min(tile_size),
                },
            });
        }
    }
    tiles
}

/// Split a tile into (up to) four children at the next level. Children
/// smaller than one pixel are dropped.
pub fn subdivide(descriptor: &TileDescriptor) -> Vec<TileDescriptor> {
    let TileBounds {
        pixel_x,
        pixel_y,
        width,
        height,
    } = descriptor.bounds;
    let half_w = width / 2;
    let half_h = height / 2;
    let mut children = Vec::with_capacity(4);
    let quadrants = [
        (0u32, 0u32, half_w, half_h),
        (half_w, 0, width - half_w, half_h),
        (0, half_h, half_w, height - half_h),
        (half_w, half_h, width - half_w, height - half_h),
    ];
    for (i, (ox, oy, w, h)) in quadrants.into_iter().enumerate() {
        if w == 0 || h == 0 {
            continue;
        }
        children.push(TileDescriptor {
            id: TileId {
                level: descriptor.id.level + 1,
                x: descriptor.id.x * 2 + (i as u32 % 2),
                y: descriptor.id.y * 2 + (i as u32 / 2),
            },
            bounds: TileBounds {
                pixel_x: pixel_x + ox,
                pixel_y: pixel_y + oy,
                width: w,
                height: h,
            },
        });
    }
    children
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_covers_frame_exactly_once() {
        let tiles = base_grid(100, 70, 32);
        assert_eq!(tiles.len(), 4 * 3);
        let total: u64 = tiles.iter().map(|t| t.bounds.pixel_count()).sum();
        assert_eq!(total, 100 * 70);
        // Edge tiles clip.
        let last = tiles.last().expect("grid nonempty");
        assert_eq!(last.bounds.width, 100 - 96);
        assert_eq!(last.bounds.height, 70 - 64);
    }

    #[test]
    fn subdivision_partitions_parent() {
        let parent = TileDescriptor {
            id: TileId {
                level: 0,
                x: 1,
                y: 2,
            },
            bounds: TileBounds {
                pixel_x: 64,
                pixel_y: 128,
                width: 65,
                height: 64,
            },
        };
        let children = subdivide(&parent);
        assert_eq!(children.len(), 4);
        let total: u64 = children.iter().map(|c| c.bounds.pixel_count()).sum();
        assert_eq!(total, parent.bounds.pixel_count());
        assert!(children.iter().all(|c| c.id.level == 1));
    }

    #[test]
    fn one_pixel_tile_does_not_subdivide_into_empties() {
        let parent = TileDescriptor {
            id: TileId {
                level: 3,
                x: 0,
                y: 0,
            },
            bounds: TileBounds {
                pixel_x: 0,
                pixel_y: 0,
                width: 1,
                height: 1,
            },
        };
        let children = subdivide(&parent);
        assert_eq!(children.len(), 1);
        assert_eq!(children[0].bounds.pixel_count(), 1);
    }
}
