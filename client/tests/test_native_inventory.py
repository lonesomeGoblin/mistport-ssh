"""Exercise the installed Windows inventory against real offline inputs."""

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import native_inventory as native


class NativeInventory(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.archives = Path(os.environ["MISTPORT_ARCHIVES"])
        cls.documents = native.inventory(cls.archives)
        cls.notices = cls.documents["THIRD-PARTY-native.txt"]
        cls.bom = json.loads(cls.documents["native.cdx.json"])

    def test_installer_inputs_match_rebuilt_documents(self):
        resources = json.loads((native.TAURI / "tauri.nsis.conf.json").read_text())["bundle"]["resources"]
        for name, contents in self.documents.items():
            path = "target/notices/" + name
            self.assertEqual(resources[path], "licenses/" + name)
            self.assertEqual((native.TAURI / path).read_bytes(), contents.encode())
            self.assertNotRegex(contents, r"\b[A-Za-z]:[\\/]|file:///|/Users/|/home/")

    def test_full_graph_and_download_sources(self):
        components = self.bom["components"]
        root = self.bom["metadata"]["component"]["bom-ref"]
        refs = {p["bom-ref"] for p in components}
        self.assertEqual(len(refs), len(components))
        edges = {node["ref"]: node["dependsOn"] for node in self.bom["dependencies"]}
        self.assertEqual(set(edges), refs | {root})
        reached, queue = set(), [root]
        while queue:
            ref = queue.pop()
            if ref not in reached:
                reached.add(ref)
                queue.extend(edges[ref])
        self.assertEqual(set(edges), reached)
        for package in components:
            self.assertRegex(package["hashes"][0]["content"], "^[0-9a-f]{64}$")
            if "purl" in package:
                name, version = package["name"], package["version"]
                self.assertIn(f"https://crates.io/api/v1/crates/{name}/{version}/download\n", self.notices)
        self.assertIn("sqlite", edges["pkg:cargo/libsqlite3-sys@0.41.0"])
        self.assertIn("loader", edges["pkg:cargo/webview2-com-sys@0.39.1"])

    def test_notices_include_supplements_and_nested_licenses(self):
        for path in (*native.SUPPLEMENTS.values(), "ring-0.17.14/third_party/fiat/LICENSE",
                     "ring-0.17.14/src/polyfill/once_cell/LICENSE-MIT",
                     f"{native.SDK}/NOTICE.txt", f"{native.SDK}/LICENSE.txt",
                     f"{native.NSIS}/nsis-3.13/COPYING", f"{native.PLUGIN}/LICENSE_MIT"):
            self.assertIn("\n" + path + "\n", self.notices)
        self.assertIn("Copyright (c) 2021 Bill Avery", self.notices)
        self.assertTrue("nsis-3.13/Docs/Modern UI 2/License.txt" in self.notices)
        self.assertTrue("Copyright © 2002-2026 Joost Verburg" in self.notices)

    def test_modified_sdk_is_rejected_before_parsing(self):
        with tempfile.TemporaryDirectory() as directory:
            archives = Path(directory)
            (archives / native.SDK).write_bytes(b"invalid")
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                native.extra_components(archives, {}, "", "")

    def test_different_embedded_loader_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "loader"):
            native.extra_components(self.archives, {}, "0" * 64, "")

    def test_blank_or_unsafe_licenses_are_rejected(self):
        for data in (b"\r\n", b"binary\x00", "hidden\u202e".encode()):
            with self.assertRaises(ValueError):
                native.read_text(data)


if __name__ == "__main__":
    unittest.main()
