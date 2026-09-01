#!/usr/bin/env python3
"""Create a deterministic, traversal-safe ZIP for the embedded GS runtime."""

from __future__ import annotations

import argparse
import hashlib
import os
import stat
import sys
import zipfile
from pathlib import Path

PROGRAM_NAMES = {"gs", "gs.exe", "gswin64c.exe", "gswin32c.exe"}
FIXED_TIMESTAMP = (1980, 1, 1, 0, 0, 0)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("staging", type=Path, help="runtime tree containing bin/gs")
    parser.add_argument("output", type=Path, help="destination ZIP")
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    root = args.staging.resolve(strict=True)
    output = args.output.resolve(strict=False)
    programs = [root / "bin" / name for name in PROGRAM_NAMES]
    if not any(program.is_file() for program in programs):
        raise SystemExit("staging tree has no supported Ghostscript command in bin/")

    files: list[Path] = []
    for path in root.rglob("*"):
        if path.is_symlink():
            raise SystemExit(f"symbolic links are not allowed in runtime: {path}")
        if path.is_file() and path.name != ".DS_Store":
            files.append(path)
    files.sort(key=lambda path: path.relative_to(root).as_posix())

    output.parent.mkdir(parents=True, exist_ok=True)
    temporary = output.with_name(f".{output.name}.tmp")
    try:
        with zipfile.ZipFile(
            temporary,
            "w",
            compression=zipfile.ZIP_DEFLATED,
            compresslevel=9,
            strict_timestamps=True,
        ) as archive:
            for path in files:
                relative = path.relative_to(root).as_posix()
                mode = stat.S_IMODE(path.stat().st_mode)
                if path.name.lower() in PROGRAM_NAMES:
                    mode = 0o755
                info = zipfile.ZipInfo(relative, FIXED_TIMESTAMP)
                info.create_system = 3
                info.external_attr = (stat.S_IFREG | mode) << 16
                info.compress_type = zipfile.ZIP_DEFLATED
                with path.open("rb") as source, archive.open(info, "w") as target:
                    while chunk := source.read(1024 * 1024):
                        target.write(chunk)
        os.replace(temporary, output)
    finally:
        if temporary.exists():
            temporary.unlink()

    digest = hashlib.sha256(output.read_bytes()).hexdigest()
    print(f"{digest}  {output.name}")
    print(f"{output.stat().st_size} bytes; {len(files)} files", file=sys.stderr)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

