"""Dataset inspection: statistics report plus scientific-field plots.

Usage:
    chi-codec-inspect <dataset_dir> [--output reports/dataset-inspection]
"""

from __future__ import annotations

import argparse
from pathlib import Path

import numpy as np

from chi_codec.data.reader import ChiDataset, torch_report


def inspect(dataset_dir: str, output_dir: str) -> Path:
    dataset = ChiDataset.open(dataset_dir)
    out = Path(output_dir)
    out.mkdir(parents=True, exist_ok=True)

    lines: list[str] = []
    lines.append("# Dataset inspection report\n")
    lines.append(f"Dataset: `{dataset.manifest['name']}` at `{dataset_dir}`")
    lines.append(f"Schema version: {dataset.manifest['schema_version']}")
    generator = dataset.manifest["generator"]
    lines.append(
        f"Generator: {generator['formula']} (renderer commit "
        f"`{generator['renderer_commit']}`)"
    )
    lines.append(f"Backend: {torch_report()}")
    lines.append(f"Samples: {len(dataset.sample_ids())} in "
                 f"{len(dataset.families())} families\n")

    lines.append(
        "| sample | class | level | zoom | teacher | escaped | interior "
        "| unresolved | failed | boundary frac | smooth range | invalid |"
    )
    lines.append("|---|---|---|---|---|---|---|---|---|---|---|---|")

    total_invalid = 0
    for sample_id in dataset.sample_ids():
        sample = dataset.load(sample_id)  # checksum + validation enforced
        counts = sample.meta["status_counts"]
        smooth_valid = sample.smooth_norm[sample.valid_smooth == 1]
        smooth_range = (
            f"{smooth_valid.min():.3f}..{smooth_valid.max():.3f}"
            if smooth_valid.size
            else "-"
        )
        invalid = int((~np.isfinite(sample.smooth_norm)).sum())
        total_invalid += invalid
        lines.append(
            f"| {sample_id} | {sample.meta['class']} | {sample.level} "
            f"| 10^{sample.meta['zoom_log10']:.1f} | {sample.meta['teacher']} "
            f"| {counts['escaped']} | {counts['interior_candidate']} "
            f"| {counts['unresolved']} | {counts['numerical_failure']} "
            f"| {sample.meta['boundary_fraction']:.4f} | {smooth_range} "
            f"| {invalid} |"
        )

    lines.append(
        f"\nTotal non-finite values across all smooth channels: {total_invalid}"
    )
    lines.append("All checksum, mask, and spot-value validations passed "
                 "(loading fails otherwise).\n")

    # Example scientific-field plots: one figure per family at level 0.
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    for family_id, sample_ids in dataset.families().items():
        sample = dataset.load(sorted(sample_ids)[0])
        fig, axes = plt.subplots(1, 4, figsize=(16, 4.2))
        for ax, (name, cmap) in zip(
            axes,
            [
                ("status", "viridis"),
                ("iter_norm", "magma"),
                ("smooth_norm", "twilight"),
                ("boundary", "inferno"),
            ],
        ):
            im = ax.imshow(getattr(sample, name), cmap=cmap)
            ax.set_title(f"{sample.sample_id}: {name}")
            ax.axis("off")
            fig.colorbar(im, ax=ax, fraction=0.046)
        figure_path = out / f"{family_id}.png"
        fig.savefig(figure_path, dpi=110, bbox_inches="tight")
        plt.close(fig)
        lines.append(f"![{family_id}]({family_id}.png)")

    report_path = out / "report.md"
    report_path.write_text("\n".join(lines))
    return report_path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dataset_dir")
    parser.add_argument("--output", default="reports/dataset-inspection")
    args = parser.parse_args()
    report = inspect(args.dataset_dir, args.output)
    print(f"wrote {report}")


if __name__ == "__main__":
    main()
