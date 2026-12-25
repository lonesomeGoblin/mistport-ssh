"""Prepare the Tauri Windows NSIS tool cache from reviewed archives only."""

import io
import os
import stat
import sys
import tempfile
import zipfile
from pathlib import Path, PureWindowsPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
from native_inventory import ARCHIVES, NSIS, PLUGIN, metadata, verified


def tool_files(archives):
    # Tauri keeps the plugin bundle and a second copy in the NSIS tree.
    files = {}
    for source, roots in (
        (NSIS, (Path(),)),
        (PLUGIN, (Path("NSIS-plugins/nsis_tauri_utils-0.6.1"), Path("nsis-3.13"))),
    ):
        data = verified(archives / source, ARCHIVES[source])
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for entry in archive.infolist():
                if entry.is_dir():
                    continue
                name = PureWindowsPath(entry.filename)
                if name.anchor or ".." in name.parts or ":" in entry.filename:
                    raise ValueError("Unexpected NSIS archive path")
                for root in roots:
                    path = root.joinpath(*name.parts)
                    if path in files:
                        raise ValueError("Duplicate NSIS archive file")
                    files[path] = archive.read(entry)
    return files


def checked_stat(path):
    info = path.lstat()
    if stat.S_ISLNK(info.st_mode) or (
        getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    ):
        raise ValueError("Linked NSIS cache path")
    return info


def verify(root, files):
    remaining = set(files)
    directories = {parent for name in files for parent in name.parents}
    pending = [Path()]
    while pending:
        relative = pending.pop()
        for path in (root / relative).iterdir():
            name = relative / path.name
            info = checked_stat(path)
            if name in directories and stat.S_ISDIR(info.st_mode):
                pending.append(name)
            elif (name in remaining and stat.S_ISREG(info.st_mode) and info.st_nlink == 1
                  and info.st_size == len(files[name]) and path.read_bytes() == files[name]):
                remaining.remove(name)
            else:
                raise ValueError("Unexpected NSIS cache entry. Use a fresh Cargo target directory.")
    if remaining:
        raise ValueError("Incomplete NSIS cache. Use a fresh Cargo target directory.")


def prepare(archives, target):
    files = tool_files(archives)
    root = target / ".tauri"
    for path in [*reversed(root.parents), root]:
        try:
            info = checked_stat(path)
        except FileNotFoundError:
            if path == root:
                break
            path.mkdir()
        else:
            if not stat.S_ISDIR(info.st_mode):
                raise ValueError("Invalid NSIS cache directory")
    else:
        verify(root, files)
        return

    # Publish only a complete new tree. Never overwrite an existing cache.
    with tempfile.TemporaryDirectory(dir=target) as stage:
        candidate = Path(stage) / "tools"
        for name, contents in files.items():
            path = candidate / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as file:
                file.write(contents)
        verify(candidate, files)
        candidate.rename(root)
    verify(root, files)


if __name__ == "__main__":
    prepare(Path(os.environ["MISTPORT_ARCHIVES"]), Path(metadata()["target_directory"]))
    print("NSIS tools verified against pinned archives")
