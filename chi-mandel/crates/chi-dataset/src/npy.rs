//! Minimal NPY v1.0 writer: little-endian C-order 2-D arrays.
//!
//! The format is documented at
//! https://numpy.org/devdocs/reference/generated/numpy.lib.format.html
//! and is stable; writing it directly keeps the exporter dependency-free
//! and byte-deterministic.

use std::io::Write;

fn write_npy<W: Write>(
    mut out: W,
    dtype: &str,
    rows: u32,
    cols: u32,
    data: &[u8],
) -> std::io::Result<()> {
    let mut header =
        format!("{{'descr': '{dtype}', 'fortran_order': False, 'shape': ({rows}, {cols}), }}");
    // Pad with spaces so magic + length + header is a multiple of 64,
    // terminated by newline (per spec).
    let unpadded = 10 + header.len() + 1;
    let padding = (64 - unpadded % 64) % 64;
    header.push_str(&" ".repeat(padding));
    header.push('\n');

    out.write_all(b"\x93NUMPY\x01\x00")?;
    out.write_all(&(header.len() as u16).to_le_bytes())?;
    out.write_all(header.as_bytes())?;
    out.write_all(data)?;
    Ok(())
}

pub fn write_npy_u8<W: Write>(out: W, rows: u32, cols: u32, values: &[u8]) -> std::io::Result<()> {
    debug_assert_eq!(values.len(), rows as usize * cols as usize);
    write_npy(out, "|u1", rows, cols, values)
}

pub fn write_npy_u32<W: Write>(
    out: W,
    rows: u32,
    cols: u32,
    values: &[u32],
) -> std::io::Result<()> {
    debug_assert_eq!(values.len(), rows as usize * cols as usize);
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    write_npy(out, "<u4", rows, cols, &bytes)
}

pub fn write_npy_f32<W: Write>(
    out: W,
    rows: u32,
    cols: u32,
    values: &[f32],
) -> std::io::Result<()> {
    debug_assert_eq!(values.len(), rows as usize * cols as usize);
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    write_npy(out, "<f4", rows, cols, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_64_byte_aligned_and_magic_correct() {
        let mut buffer = Vec::new();
        write_npy_f32(&mut buffer, 2, 3, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).expect("writes");
        assert_eq!(&buffer[..6], b"\x93NUMPY");
        let header_len = u16::from_le_bytes([buffer[8], buffer[9]]) as usize;
        assert_eq!((10 + header_len) % 64, 0);
        // Payload is 6 f32 little-endian values right after the header.
        let payload = &buffer[10 + header_len..];
        assert_eq!(payload.len(), 24);
        assert_eq!(
            f32::from_le_bytes(payload[0..4].try_into().expect("4 bytes")),
            1.0
        );
    }
}
