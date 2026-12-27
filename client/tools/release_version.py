"""Read-only identity, version and installation preflight for the Windows NSIS build and its native SBOM."""

import argparse
import json
import re
import tomllib
from pathlib import Path

CLIENT = Path(__file__).resolve().parents[1]
APP = "mistport-ssh"
WINDOWS_OVERLAYS = {"tauri.windows.conf.json", "tauri.windows.conf.json5", "tauri.windows.toml"}
NUMBER = r"(?:0|[1-9][0-9]*)"
CORE = rf"{NUMBER}\.{NUMBER}\.{NUMBER}"


def document(path):
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".json":
        return json.loads(text)
    return tomllib.loads(text)


def verify_installer(tauri, override):
    # The reviewed package relies on a local runtime and an explicit hook,
    # including before an interactive upgrade can remove the old installation.
    bundle = override.get("bundle")
    if not isinstance(bundle, dict) or not isinstance(bundle.get("windows"), dict):
        raise ValueError("Expected NSIS bundle.windows settings")
    windows = bundle["windows"]
    if windows.get("allowDowngrades") is not False:
        raise ValueError("Disable in-place downgrades")
    if windows.get("webviewInstallMode") != {"type": "skip"}:
        raise ValueError("Expected a preinstalled WebView2 runtime")
    nsis = windows.get("nsis")
    if not isinstance(nsis, dict) or nsis.get("installMode") != "currentUser":
        raise ValueError("Expected current-user NSIS installation")
    hook = tauri / "installer-hooks.nsh"
    if nsis.get("installerHooks") != f"./{hook.name}":
        raise ValueError("Expected NSIS binding to ./installer-hooks.nsh")
    if hook.is_symlink() or not hook.is_file() or hook.stat().st_size == 0:
        raise ValueError("Expected a nonempty, regular installer-hooks.nsh file")


def verify(client, tag=None):
    tauri = client / "src-tauri"
    package = document(client / "package.json")
    version = package["version"]
    if not re.fullmatch(rf"{CORE}(?:-(?:dev|alpha|beta|rc)\.{NUMBER})?", version):
        raise ValueError("Unexpected client version")
    if tag is not None and (tag != f"v{version}" or "-dev." in version or "-alpha." in version):
        raise ValueError("Expected a matching beta, rc or stable tag")

    entries = document(tauri / "Cargo.lock")["package"]
    roots = [entry for entry in entries if entry["name"] == APP and "source" not in entry]
    if len(roots) != 1:
        raise ValueError("Expected one local application in Cargo.lock")
    component = document(tauri / "target/notices/native.cdx.json")["metadata"]["component"]
    if component["type"] != "application":
        raise ValueError("Expected application metadata in native.cdx.json")
    for source, item in (
        ("package.json", package),
        ("Cargo.toml", document(tauri / "Cargo.toml")["package"]),
        ("Cargo.lock", roots[0]),
        ("native.cdx.json", component),
    ):
        if item["name"] != APP or item["version"] != version:
            raise ValueError(f"Application name or version mismatch in {source}")

    # Tauri can merge a platform file before the explicit NSIS override.
    # Keep the audited inputs identical even when preflight runs on a case-sensitive host.
    if any(entry.name.casefold() in WINDOWS_OVERLAYS for entry in tauri.iterdir()):
        raise ValueError("Unexpected Windows overlay in src-tauri")

    config = document(tauri / "tauri.conf.json")
    override = document(tauri / "tauri.nsis.conf.json")
    if not isinstance(config, dict) or not isinstance(override, dict):
        raise ValueError("Expected Tauri configuration objects")
    for key, expected in (
        ("version", version),
        ("productName", "Mistport SSH"),
        ("identifier", "io.github.lonesomegoblin.mistport-ssh"),
    ):
        if config.get(key) != expected or override.get(key, expected) != expected:
            raise ValueError(f"Unexpected Tauri {key}")

    # Without a rename Tauri uses the Cargo executable. NSIS inherits any
    # omitted build fields from the base configuration, including frontendDist.
    for settings, default_dist in ((config, None), (override, "../dist")):
        # Serde also accepts kebab-case aliases. Require one spelling across
        # both files so aliases cannot silently escape the checks above.
        if "product-name" in settings or "main-binary-name" in settings:
            raise ValueError("Use canonical Tauri productName and mainBinaryName")
        if settings.get("mainBinaryName", APP) != APP:
            raise ValueError("Unexpected Tauri mainBinaryName")
        build = settings.get("build", {})
        if not isinstance(build, dict) or "frontend-dist" in build:
            raise ValueError("Expected Tauri build object with canonical field names")
        if build.get("frontendDist", default_dist) != "../dist":
            raise ValueError("Unexpected Tauri frontendDist")
    verify_installer(tauri, override)
    return version


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", help="also require a matching release tag, e.g. v1.0.0-rc.1")
    args = parser.parse_args()
    print("Windows client metadata matches", verify(CLIENT, args.tag))
