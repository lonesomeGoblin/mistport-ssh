"""Exercise the pinned Windows installer cache without running its binaries."""

import json
import os
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import native_inventory as native
import nsis_cache as cache


class InstallerCache(unittest.TestCase):
    def setUp(self):
        self.archives = Path(os.environ["MISTPORT_ARCHIVES"])
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.target = Path(directory.name)
        self.root = self.target / ".tauri"

    def test_nsis_build_requires_project_local_verified_tools(self):
        config = json.loads((native.TAURI / "tauri.nsis.conf.json").read_text())
        self.assertTrue(config["bundle"]["useLocalToolsDir"])
        self.assertIn("&& python -I -B tools/nsis_cache.py", config["build"]["beforeBuildCommand"])

    def test_clean_cache_matches_archives_and_reuse_preserves_files(self):
        cache.prepare(self.archives, self.target)
        binary = self.root / "nsis-3.13/Bin/makensis.exe"
        with zipfile.ZipFile(self.archives / native.NSIS) as nsis:
            self.assertEqual(binary.read_bytes(), nsis.read("nsis-3.13/Bin/makensis.exe"))
        name = "Plugins/x86-unicode/nsis_tauri_utils.dll"
        with zipfile.ZipFile(self.archives / native.PLUGIN) as plugin:
            for relative in ("nsis-3.13", "NSIS-plugins/nsis_tauri_utils-0.6.1"):
                self.assertEqual((self.root / relative / name).read_bytes(), plugin.read(name))
        before = binary.stat()
        cache.prepare(self.archives, self.target)
        self.assertTrue(os.path.samestat(before, binary.stat()))
        self.assertEqual(before.st_mtime_ns, binary.stat().st_mtime_ns)

    def test_bad_archive_never_populates_cache(self):
        (self.target / native.NSIS).write_bytes(b"invalid")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            cache.prepare(self.target, self.target)
        self.assertFalse(self.root.exists())

    def test_reject_changed_missing_and_additional_files_without_repair(self):
        cache.prepare(self.archives, self.target)
        binary = self.root / "nsis-3.13/Bin/makensis.exe"
        original = binary.read_bytes()
        binary.write_bytes(bytes([original[0] ^ 1]) + original[1:])
        with self.assertRaises(ValueError):
            cache.prepare(self.archives, self.target)
        self.assertNotEqual(original, binary.read_bytes())
        binary.unlink()
        with self.assertRaises(ValueError):
            cache.prepare(self.archives, self.target)
        self.assertFalse(binary.exists())
        binary.write_bytes(original)
        extra = binary.with_name("extra.dll")
        extra.write_bytes(b"unknown")
        with self.assertRaises(ValueError):
            cache.prepare(self.archives, self.target)
        self.assertEqual(extra.read_bytes(), b"unknown")

    def test_reject_linked_binary_even_when_bytes_match(self):
        cache.prepare(self.archives, self.target)
        binary = self.root / "nsis-3.13/Bin/makensis.exe"
        (self.target / "linked.exe").hardlink_to(binary)
        with self.assertRaises(ValueError):
            cache.prepare(self.archives, self.target)


if __name__ == "__main__":
    unittest.main()
