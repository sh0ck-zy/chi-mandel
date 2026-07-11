//! Deterministic scientific-field dataset exporter (compression track C0).
//!
//! The exact renderer is the teacher: every exported channel derives
//! from direct f64 or arbitrary-precision evaluation, never from
//! approximated strategies. Colorized RGB is intentionally absent —
//! models train on scientific fields (track doc §4).

pub mod export;
pub mod npy;
pub mod schema;

pub use export::{export_dataset, ExportError, ExportProgress};
pub use schema::{DatasetManifest, DatasetSuite, FamilySpec, SampleMeta, SCHEMA_VERSION};
