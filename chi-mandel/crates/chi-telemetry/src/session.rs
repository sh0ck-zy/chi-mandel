//! JSONL session export: one frame report per line, append-only.

use crate::report::FrameReport;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::Path;

pub struct SessionWriter {
    out: BufWriter<File>,
    pub frames_written: u64,
}

impl SessionWriter {
    /// Create (or append to) a JSONL session file.
    pub fn open(path: &Path) -> std::io::Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            out: BufWriter::new(file),
            frames_written: 0,
        })
    }

    pub fn write(&mut self, report: &FrameReport) -> std::io::Result<()> {
        serde_json::to_writer(&mut self.out, report)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        self.out.write_all(b"\n")?;
        self.out.flush()?;
        self.frames_written += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_one_json_object_per_line() {
        let dir = std::env::temp_dir().join("chi-telemetry-test");
        let path = dir.join("session.jsonl");
        let _ = std::fs::remove_file(&path);

        let mut writer = SessionWriter::open(&path).expect("opens");
        for generation in 0..3 {
            writer
                .write(&FrameReport {
                    generation,
                    ..Default::default()
                })
                .expect("writes");
        }
        assert_eq!(writer.frames_written, 3);
        drop(writer);

        let text = std::fs::read_to_string(&path).expect("reads");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3);
        for (i, line) in lines.iter().enumerate() {
            let report: FrameReport = serde_json::from_str(line).expect("parses");
            assert_eq!(report.generation, i as u64);
        }
    }
}
