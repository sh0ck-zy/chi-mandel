"""Dataset reader for Ç-Mandel scientific-field exports (schema v1).

Every load verifies integrity against the Rust-side FNV-1a checksums
and spot values; corruption or schema drift fails loudly. No silent
NaN/Inf handling (track restriction): validation reports them.
"""

from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

SUPPORTED_SCHEMA_VERSIONS = {1}

CHANNEL_FILES = {
    "status": ("status.npy", np.uint8),
    "iterations": ("iterations.npy", np.uint32),
    "iter_norm": ("iter_norm.npy", np.float32),
    "smooth_norm": ("smooth_norm.npy", np.float32),
    "valid_smooth": ("valid_smooth.npy", np.uint8),
    "boundary": ("boundary.npy", np.float32),
    "confidence": ("confidence.npy", np.uint8),
}

STATUS_ESCAPED = 0
STATUS_INTERIOR_CANDIDATE = 1
STATUS_UNRESOLVED = 2
STATUS_NUMERICAL_FAILURE = 3


def fnv1a_hex(data: bytes) -> str:
    """FNV-1a, mirroring chi-dataset's Rust implementation."""
    h = 0xCBF29CE484222325
    for b in data:
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


class DatasetError(RuntimeError):
    pass


@dataclass
class Sample:
    """One exported viewport with all scientific channels loaded."""

    meta: dict
    status: np.ndarray
    iterations: np.ndarray
    iter_norm: np.ndarray
    smooth_norm: np.ndarray
    valid_smooth: np.ndarray
    boundary: np.ndarray
    confidence: np.ndarray

    @property
    def sample_id(self) -> str:
        return self.meta["sample_id"]

    @property
    def family_id(self) -> str:
        return self.meta["family_id"]

    @property
    def level(self) -> int:
        return self.meta["level"]

    @property
    def shape(self) -> tuple[int, int]:
        return self.status.shape

    def channels(self) -> dict[str, np.ndarray]:
        return {name: getattr(self, name) for name in CHANNEL_FILES}

    def validate(self) -> list[str]:
        """Return a list of integrity violations (empty = clean)."""
        problems: list[str] = []
        expected_shape = (self.meta["pixel_height"], self.meta["pixel_width"])
        for name, array in self.channels().items():
            if array.shape != expected_shape:
                problems.append(
                    f"{name}: shape {array.shape} != metadata {expected_shape}"
                )
        for name in ("iter_norm", "smooth_norm", "boundary"):
            array = getattr(self, name)
            if not np.isfinite(array).all():
                problems.append(f"{name}: contains NaN/Inf")
            if array.min() < 0.0 or array.max() > 1.0:
                problems.append(
                    f"{name}: values outside [0,1] ({array.min()}..{array.max()})"
                )
        if not np.isin(self.status, [0, 1, 2, 3]).all():
            problems.append("status: values outside 0..3")
        if ((self.valid_smooth == 1) != (self.status == STATUS_ESCAPED)).any():
            problems.append("valid_smooth mask disagrees with escaped status")
        for spot in self.meta["spot_checks"]:
            y, x = spot["py"], spot["px"]
            if int(self.status[y, x]) != spot["status"]:
                problems.append(f"spot ({x},{y}): status mismatch")
            if int(self.iterations[y, x]) != spot["iteration"]:
                problems.append(f"spot ({x},{y}): iteration mismatch")
            if not np.isclose(
                float(self.smooth_norm[y, x]), spot["smooth_norm"], atol=1e-6
            ):
                problems.append(f"spot ({x},{y}): smooth_norm mismatch")
        return problems


@dataclass
class ChiDataset:
    root: Path
    manifest: dict
    samples_meta: list[dict] = field(default_factory=list)

    @classmethod
    def open(cls, root: str | Path) -> "ChiDataset":
        root = Path(root)
        manifest_path = root / "manifest.json"
        if not manifest_path.exists():
            raise DatasetError(
                f"no manifest.json in {root}; generate the dataset with "
                "`cargo run --release -p chi-cli -- dataset "
                "--suite fixtures/datasets/fixture-v1.json "
                f"--output {root}`"
            )
        manifest = json.loads(manifest_path.read_text())
        version = manifest.get("schema_version")
        if version not in SUPPORTED_SCHEMA_VERSIONS:
            raise DatasetError(f"unsupported schema version {version}")
        return cls(root=root, manifest=manifest, samples_meta=manifest["samples"])

    def sample_ids(self) -> list[str]:
        return [m["sample_id"] for m in self.samples_meta]

    def families(self) -> dict[str, list[str]]:
        out: dict[str, list[str]] = {}
        for m in self.samples_meta:
            out.setdefault(m["family_id"], []).append(m["sample_id"])
        return out

    def load(self, sample_id: str, verify_checksums: bool = True) -> Sample:
        meta = next(
            (m for m in self.samples_meta if m["sample_id"] == sample_id), None
        )
        if meta is None:
            raise DatasetError(f"unknown sample {sample_id!r}")
        directory = self.root / sample_id

        arrays: dict[str, np.ndarray] = {}
        for name, (filename, dtype) in CHANNEL_FILES.items():
            path = directory / filename
            raw = path.read_bytes()
            if verify_checksums:
                expected = meta["checksums"][name]
                actual = fnv1a_hex(raw)
                if actual != expected:
                    raise DatasetError(
                        f"{sample_id}/{filename}: checksum {actual} != "
                        f"manifest {expected} (corrupt or stale export)"
                    )
            array = np.load(path)
            if array.dtype != dtype:
                raise DatasetError(
                    f"{sample_id}/{filename}: dtype {array.dtype} != {dtype}"
                )
            arrays[name] = array

        sample = Sample(meta=meta, **arrays)
        problems = sample.validate()
        if problems:
            raise DatasetError(f"{sample_id} failed validation: {problems}")
        return sample

    def load_all(self) -> list[Sample]:
        return [self.load(sample_id) for sample_id in self.sample_ids()]


def torch_report() -> str:
    """Report torch/MPS availability without requiring torch (track
    prompt item 8): CPU fallback always works because arrays are numpy."""
    try:
        import torch
    except ImportError:
        return "torch: not installed (numpy-only mode)"
    mps = torch.backends.mps.is_available()
    return f"torch {torch.__version__}, MPS available: {mps}"


def to_torch(sample: Sample, device: str | None = None):
    """Stack training channels into a float32 torch tensor (C, H, W)."""
    import torch

    stacked = np.stack(
        [
            (sample.status == STATUS_ESCAPED).astype(np.float32),
            sample.iter_norm.astype(np.float32),
            sample.smooth_norm.astype(np.float32),
            sample.valid_smooth.astype(np.float32),
            sample.boundary.astype(np.float32),
        ]
    )
    tensor = torch.from_numpy(stacked)
    if device is not None:
        tensor = tensor.to(device)
    return tensor
