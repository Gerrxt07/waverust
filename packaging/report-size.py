#!/usr/bin/env python3
"""Report compressed and expanded Windows release size without extracting files."""
import argparse
import pathlib
import zipfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=pathlib.Path)
    args = parser.parse_args()
    groups = {"App executable": [0, 0], "Download tools": [0, 0], "Other files": [0, 0]}
    with zipfile.ZipFile(args.archive) as archive:
        for entry in archive.infolist():
            if entry.is_dir():
                continue
            path = pathlib.PurePosixPath(entry.filename)
            if path.name.lower() == "waverust.exe":
                group = "App executable"
            elif "tools" in path.parts:
                group = "Download tools"
            else:
                group = "Other files"
            groups[group][0] += entry.compress_size
            groups[group][1] += entry.file_size
    print("Component              ZIP payload MiB   Expanded MiB")
    for name, (compressed, expanded) in groups.items():
        print(f"{name:23} {compressed / 2**20:14.2f} {expanded / 2**20:14.2f}")
    print(f"Archive on disk: {args.archive.stat().st_size / 2**20:.2f} MiB")
    print("ZIP payload excludes archive headers; this is not a measured slim release.")


if __name__ == "__main__":
    main()
