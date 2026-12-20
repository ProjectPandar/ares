#!/usr/bin/env python3
"""Stage a nextest JUnit report and failed tests' artifact directories within a byte cap."""
from __future__ import annotations

import argparse
import shutil
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

DEFAULT_MAX_BYTES = 100 * 1024 * 1024
PAYLOAD_SUFFIXES = {".gcode", ".3mf", ".stl"}


def test_dir(binary_id: str, test_name: str) -> Path:
    return Path(*binary_id.split("::")) / Path(*test_name.split("::"))


def failed_cases(junit: Path) -> list[tuple[str, str]]:
    root = ET.parse(junit).getroot()
    failed: list[tuple[str, str]] = []
    for case in root.iter("testcase"):
        if case.find("failure") is not None or case.find("error") is not None:
            failed.append((case.get("classname", ""), case.get("name", "")))
    return failed


def copy_limited(source: Path, target: Path, remaining: int) -> tuple[int, int]:
    size = source.stat().st_size
    target.parent.mkdir(parents=True, exist_ok=True)
    if size == 0:
        target.write_bytes(b"")
        return size, 0
    limit = min(size, max(remaining, 0))
    if limit == 0:
        return size, 0
    copied = 0
    with source.open("rb") as reader, target.open("wb") as writer:
        while copied < limit:
            chunk = reader.read(min(65536, limit - copied))
            if not chunk:
                break
            writer.write(chunk)
            copied += len(chunk)
    return size, copied


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--junit", required=True)
    parser.add_argument("--artifacts-root", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--max-bytes", type=int, default=DEFAULT_MAX_BYTES)
    args = parser.parse_args()

    junit = Path(args.junit)
    root = Path(args.artifacts_root)
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)

    if not junit.is_file():
        (out / "collection-summary.txt").write_text(f"junit: missing ({junit})\n")
        print(f"junit missing: {junit}", file=sys.stderr)
        return 0

    shutil.copyfile(junit, out / "junit.xml")
    cases = failed_cases(junit)
    (out / "failed-tests.txt").write_text(
        "".join(f"{binary_id} {name}\n" for binary_id, name in cases)
    )

    copied_bytes = 0
    copied_files = 0
    missing: list[str] = []
    truncated: list[str] = []
    skipped: list[str] = []

    for binary_id, name in cases:
        source_dir = root / test_dir(binary_id, name)
        if not source_dir.is_dir():
            missing.append(f"{binary_id} {name}")
            continue
        files = sorted(
            (path for path in source_dir.rglob("*") if path.is_file()),
            key=lambda path: (
                path.suffix in PAYLOAD_SUFFIXES or path.name.endswith(".gcode.tmp"),
                str(path.relative_to(source_dir)),
            ),
        )
        for source in files:
            relative = test_dir(binary_id, name) / source.relative_to(source_dir)
            target = out / "artifacts" / relative
            remaining = max(args.max_bytes - copied_bytes, 0)
            size, copied = copy_limited(source, target, remaining)
            if size == 0:
                copied_files += 1
                continue
            if copied == 0:
                skipped.append(f"{relative} ({size} bytes)")
                continue
            copied_files += 1
            copied_bytes += copied
            if copied < size:
                truncated.append(f"{relative} ({copied}/{size} bytes)")

    summary = [
        f"junit: {junit}",
        f"failed-tests: {len(cases)}",
        f"missing-artifact-dirs: {len(missing)}",
        f"max-bytes: {args.max_bytes}",
        f"copied-bytes: {copied_bytes}",
        f"copied-files: {copied_files}",
        f"truncated-files: {len(truncated)}",
        f"skipped-files: {len(skipped)}",
    ]
    summary.extend(f"missing: {item}" for item in missing)
    summary.extend(f"truncated: {item}" for item in truncated)
    summary.extend(f"skipped: {item}" for item in skipped)
    (out / "collection-summary.txt").write_text("\n".join(summary) + "\n")
    print(f"collected {len(cases)} failed tests, {copied_bytes} bytes -> {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
