"""Ç-Mandel learned fractal-compression research package.

The Rust renderer is the source of truth: this package consumes
scientific fields it exports and never trains on colorized RGB.
"""

from chi_codec.data.reader import ChiDataset, Sample

__all__ = ["ChiDataset", "Sample"]
