"""Round-trip verification: Python-loaded arrays must agree with the
Rust exporter's checksums, spot values, and semantic invariants."""

from pathlib import Path

import numpy as np
import pytest

from chi_codec.data.reader import (
    STATUS_ESCAPED,
    ChiDataset,
    DatasetError,
    fnv1a_hex,
)

DATASET = Path(__file__).resolve().parents[3] / "datasets" / "mandelbrot-fixture-v1"

pytestmark = pytest.mark.skipif(
    not (DATASET / "manifest.json").exists(),
    reason=(
        "fixture dataset missing; generate with: cargo run --release -p chi-cli "
        "-- dataset --suite fixtures/datasets/fixture-v1.json "
        "--output datasets/mandelbrot-fixture-v1"
    ),
)


def test_fnv1a_matches_rust_reference():
    # Same constants as chi-dataset::export::fnv1a_hex; empty input is
    # the FNV offset basis.
    assert fnv1a_hex(b"") == "cbf29ce484222325"
    assert fnv1a_hex(b"a") == "af63dc4c8601ec8c"


def test_manifest_opens_and_lists_families():
    dataset = ChiDataset.open(DATASET)
    families = dataset.families()
    assert set(families) == {
        "full-set",
        "exterior",
        "interior",
        "seahorse-boundary",
        "elephant-valley",
        "moderate-deep",
    }
    # Pyramid levels are linked parent -> child.
    seahorse = [dataset.load(s) for s in sorted(families["seahorse-boundary"])]
    assert len(seahorse) == 4
    assert seahorse[0].meta["parent_sample_id"] is None
    assert seahorse[1].meta["parent_sample_id"] == seahorse[0].sample_id
    assert seahorse[0].meta["child_sample_ids"] == [seahorse[1].sample_id]


def test_every_sample_round_trips_with_checksums():
    dataset = ChiDataset.open(DATASET)
    for sample in dataset.load_all():  # checksums + validation enforced in load
        assert sample.shape == (128, 128)
        assert sample.status.dtype == np.uint8
        # No silent NaN/Inf (track restriction).
        assert np.isfinite(sample.smooth_norm).all()
        assert np.isfinite(sample.boundary).all()


def test_corruption_is_detected():
    dataset = ChiDataset.open(DATASET)
    sample_id = dataset.sample_ids()[0]
    path = DATASET / sample_id / "smooth_norm.npy"
    original = path.read_bytes()
    try:
        corrupted = bytearray(original)
        corrupted[-1] ^= 0xFF
        path.write_bytes(bytes(corrupted))
        with pytest.raises(DatasetError, match="checksum"):
            dataset.load(sample_id)
    finally:
        path.write_bytes(original)


def test_channels_are_semantically_consistent():
    dataset = ChiDataset.open(DATASET)
    interior = dataset.load("interior-L1")
    # A cardioid-interior view: overwhelmingly bounded pixels.
    assert (interior.status == STATUS_ESCAPED).mean() < 0.05

    exterior = dataset.load("exterior-L0")
    assert (exterior.status == STATUS_ESCAPED).mean() > 0.95

    boundary = dataset.load("seahorse-boundary-L0")
    assert boundary.meta["boundary_fraction"] > 0.01
    # Boundary mask concentrates where classifications meet.
    assert boundary.boundary.max() == 1.0


def test_deep_samples_use_big_teacher_only_when_needed():
    dataset = ChiDataset.open(DATASET)
    for sample in dataset.load_all():
        width = float(sample.meta["width"])
        expected = "cpu_big" if width < 1e-12 else "cpu_f64"
        assert sample.meta["teacher"] == expected, sample.sample_id


def test_torch_tensor_loading_if_available():
    torch = pytest.importorskip("torch")
    from chi_codec.data.reader import to_torch

    dataset = ChiDataset.open(DATASET)
    sample = dataset.load(dataset.sample_ids()[0])
    tensor = to_torch(sample)
    assert tensor.shape == (5, 128, 128)
    assert tensor.dtype == torch.float32
    if torch.backends.mps.is_available():
        assert to_torch(sample, device="mps").device.type == "mps"
