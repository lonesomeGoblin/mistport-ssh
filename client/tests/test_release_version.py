"""Check the real generated inventory and exercise refusal paths on isolated metadata."""

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import release_version as versions


class ReleaseVersion(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.client = Path(directory.name)
        self.tauri = self.client / "src-tauri"
        self.notices = self.tauri / "target/notices"
        self.notices.mkdir(parents=True)

    def fixture(self, version):
        app = {"name": "mistport-ssh", "version": version}
        item = f'name = "mistport-ssh"\nversion = "{version}"\n'
        config = {
            "productName": "Mistport SSH",
            "version": version,
            "identifier": "io.github.lonesomegoblin.mistport-ssh",
            "build": {"frontendDist": "../dist"},
        }
        bom = {"metadata": {"component": {"type": "application", **app}}}
        (self.client / "package.json").write_text(json.dumps(app), encoding="utf-8")
        (self.tauri / "Cargo.toml").write_text("[package]\n" + item, encoding="utf-8")
        (self.tauri / "Cargo.lock").write_text("[[package]]\n" + item, encoding="utf-8")
        (self.tauri / "tauri.conf.json").write_text(json.dumps(config), encoding="utf-8")
        windows = {
            "allowDowngrades": False,
            "webviewInstallMode": {"type": "skip"},
            "nsis": {"installMode": "currentUser", "installerHooks": "./installer-hooks.nsh"},
        }
        self.override = self.tauri / "tauri.nsis.conf.json"
        self.override.write_text(json.dumps({"bundle": {"windows": windows}}), encoding="utf-8")
        self.hook = self.tauri / "installer-hooks.nsh"
        self.hook.write_text("; test hook\n", encoding="utf-8")
        (self.notices / "native.cdx.json").write_text(json.dumps(bom), encoding="utf-8")

    def test_checked_out_build(self):
        self.assertTrue(versions.verify(versions.CLIENT))

    def test_tag_must_match_a_release(self):
        for version in ("1.0.0-beta.2", "1.0.0-rc.1", "1.0.0"):
            self.fixture(version)
            self.assertEqual(versions.verify(self.client, f"v{version}"), version)
            for tag in ("", version, "v1.0.0-rc.3", f"v{version}\n"):
                with self.subTest(tag=tag), self.assertRaises(ValueError):
                    versions.verify(self.client, tag)
        for version in ("0.1.0-dev.0", "0.1.0-alpha.1"):
            self.fixture(version)
            self.assertEqual(versions.verify(self.client), version)
            with self.assertRaises(ValueError):
                versions.verify(self.client, f"v{version}")

    def test_malformed_versions(self):
        for version in ("01.0.0", "1.2", "1.2.0-rc.01", "1.2.0-beta", "1.2.0-rc.١"):
            self.fixture(version)
            with self.subTest(version=version), self.assertRaises(ValueError):
                versions.verify(self.client)

    def test_each_source_can_block_a_mismatch(self):
        for path in (self.client / "package.json", self.tauri / "Cargo.toml",
                     self.tauri / "Cargo.lock", self.tauri / "tauri.conf.json",
                     self.notices / "native.cdx.json"):
            self.fixture("1.0.0")
            text = path.read_text(encoding="utf-8")
            path.write_text(text.replace("1.0.0", "1.0.1"), encoding="utf-8")
            with self.subTest(path=path.name), self.assertRaises(ValueError):
                versions.verify(self.client)

    def test_production_identity_and_assets_in_both_configs(self):
        for filename in ("tauri.conf.json", "tauri.nsis.conf.json"):
            for key, value in (
                ("identifier", "io.github.lonesomegoblin.mistport-ssh.fixture"),
                ("mainBinaryName", "alternate"),
                ("main-binary-name", "alternate"),
                ("product-name", "Alternate"),
                ("build", {"frontend-dist": "../dist-fixture"}),
                ("build", {"frontendDist": "../dist-fixture"}),
                ("build", {"frontendDist": None}),
                ("build", None),
            ):
                self.fixture("1.0.0")
                path = self.tauri / filename
                data = json.loads(path.read_text(encoding="utf-8"))
                data[key] = value
                path.write_text(json.dumps(data), encoding="utf-8")
                with self.subTest(file=filename, key=key, value=value), self.assertRaises(ValueError):
                    versions.verify(self.client, "v1.0.0")

    def test_unreviewed_windows_overlays_are_rejected(self):
        self.fixture("1.0.0")
        sample = '{"build": {"frontendDist": "../dist-fixture"}}'
        (self.tauri / "tauri.fixture.conf.json").write_text(sample, encoding="utf-8")
        self.assertEqual(versions.verify(self.client, "v1.0.0"), "1.0.0")
        for name, content in (
            ("tauri.windows.conf.json", sample),
            ("tauri.windows.conf.json5", sample),
            ("Tauri.windows.toml", '[build]\nfrontendDist = "../dist-fixture"'),
            ("TAURI.WINDOWS.CONF.JSON", "{}"),
        ):
            path = self.tauri / name
            path.write_text(content, encoding="utf-8")
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "Windows overlay"):
                versions.verify(self.client, "v1.0.0")
            path.unlink()

    def test_invalid_configuration_objects(self):
        for filename in ("tauri.conf.json", "tauri.nsis.conf.json"):
            self.fixture("1.0.0")
            (self.tauri / filename).write_text("null", encoding="utf-8")
            with self.subTest(file=filename), self.assertRaises(ValueError):
                versions.verify(self.client)

    def test_missing_base_assets(self):
        self.fixture("1.0.0")
        path = self.tauri / "tauri.conf.json"
        data = json.loads(path.read_text(encoding="utf-8"))
        del data["build"]["frontendDist"]
        path.write_text(json.dumps(data), encoding="utf-8")
        with self.assertRaises(ValueError):
            versions.verify(self.client)

    def test_nsis_inherits_production_assets(self):
        self.fixture("1.0.0")
        data = json.loads(self.override.read_text(encoding="utf-8"))
        data.update(mainBinaryName="mistport-ssh", build={"beforeBuildCommand": "pnpm run build"})
        self.override.write_text(json.dumps(data), encoding="utf-8")
        self.assertEqual(versions.verify(self.client, "v1.0.0"), "1.0.0")

    def test_windows_installation_policy(self):
        self.fixture("1.0.0")
        data = json.loads(self.override.read_text(encoding="utf-8"))
        bundle = data["bundle"]
        windows = bundle["windows"]
        nsis = windows["nsis"]
        missing = object()
        for section, key, invalid in (
            (data, "bundle", [None]),
            (bundle, "windows", [[]]),
            (windows, "allowDowngrades", [True, 0]),
            (windows, "webviewInstallMode", [{"type": "downloadBootstrapper"}]),
            (windows, "nsis", [None]),
            (nsis, "installMode", ["perMachine"]),
            (nsis, "installerHooks", ["./alternate.nsh"]),
        ):
            original = section.pop(key)
            for value in [missing, *invalid]:
                if value is not missing:
                    section[key] = value
                self.override.write_text(json.dumps(data), encoding="utf-8")
                with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                    versions.verify(self.client, "v1.0.0")
            section[key] = original

    def test_installer_hook_must_be_a_nonempty_file(self):
        self.fixture("1.0.0")
        self.hook.unlink()
        with self.assertRaises(ValueError):
            versions.verify(self.client)
        self.hook.touch()
        with self.assertRaises(ValueError):
            versions.verify(self.client)
        self.hook.unlink()
        self.hook.mkdir()
        with self.assertRaises(ValueError):
            versions.verify(self.client)

    def test_nsis_override_and_ambiguous_local_package(self):
        self.fixture("1.0.0")
        original = json.loads(self.override.read_text(encoding="utf-8"))
        for item in ({"version": "1.1.0"}, {"productName": "Other"}):
            self.override.write_text(json.dumps(original | item), encoding="utf-8")
            with self.assertRaises(ValueError):
                versions.verify(self.client)
        self.fixture("1.0.0")
        lock = self.tauri / "Cargo.lock"
        local = lock.read_text(encoding="utf-8")
        for text in (local + local, local + 'source = "registry"\n'):
            lock.write_text(text, encoding="utf-8")
            with self.assertRaises(ValueError):
                versions.verify(self.client)


if __name__ == "__main__":
    unittest.main()
