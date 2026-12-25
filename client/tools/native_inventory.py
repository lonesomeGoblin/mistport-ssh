"""Offline Windows native inventory. Read verified archives without unpacking them."""

import argparse
import hashlib
import io
import json
import os
import re
import subprocess
import tarfile
import tomllib
import zipfile
from pathlib import Path
from urllib.parse import quote

CLIENT = Path(__file__).resolve().parents[1]
TAURI = CLIENT / "src-tauri"
TARGET = "x86_64-pc-windows-msvc"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
# Re-review missing notices, embedded libraries and license expressions on updates.
LOCK_SHA = "4ec09ecbefc3b928225c3d8f34a9038bfd96ccb5eccced3b1b414e20117944e5"
SDK = "WebView2.1.0.3800.47.nupkg"
NSIS = "nsis-3.13.zip"
PLUGIN = "nsis_tauri_utils.zip"
ARCHIVES = {
    SDK: "56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db",
    NSIS: "ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8",
    PLUGIN: "83aede92017ac290a7f2bd606b01950cab2c0e88093d5f2dc9d2ae83bd94db96",
}
# These crates omit their license text. Use the matching reviewed sources.
SUPPLEMENTS = {
    "alloc-stdlib": "alloc-no-stdlib-3.0.0/LICENSE",
    "selectors": "cssparser-0.38.0/LICENSE",
    **dict.fromkeys(("delegate", "pageant", "russh", "russh-cryptovec", "russh-util"),
                    "Apache-2.0"),
    **dict.fromkeys(("webview2-com", "webview2-com-macros", "webview2-com-sys"),
                    "webview2-rs/LICENSE"),
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def verified(path, checksum):
    data = path.read_bytes()
    if digest(data) != checksum:
        raise ValueError(f"Unexpected SHA-256 for {path.name}")
    return data


def read_text(data, encoding="utf-8-sig"):
    text = data.decode(encoding).replace("\r\n", "\n")
    if re.search(r"[\x00-\x08\x0b-\x1f\x7f\u202a-\u202e\u2066-\u2069]", text):
        raise ValueError("Unsafe control characters in license")
    if not text.strip():
        raise ValueError("Empty license")
    return text.rstrip("\n")


def metadata():
    result = subprocess.run(
        ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
         "--filter-platform", TARGET, "--features", "tauri/custom-protocol"],
        cwd=TAURI, stdout=subprocess.PIPE, check=True,
    )
    return json.loads(result.stdout)


def crate_files(package, checksum, embedded):
    name = package["name"]
    folder = f"{name}-{package['version']}"
    source = Path(package["manifest_path"]).parent
    if package["source"] != REGISTRY or source.name != folder:
        raise ValueError(f"Expected a crates.io package for {name}")
    cache = source.parents[2] / "cache" / source.parent.name
    data = verified(cache / f"{folder}.crate", checksum)
    files = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        for entry in archive:
            leaf = entry.name.split("/")[-1]
            if not re.match("(?i)(?:unlicen[cs]e|licen[cs]e|copying|notice|copyright)", leaf):
                continue
            if not entry.isfile() or not entry.name.startswith(folder + "/"):
                raise ValueError(f"Unexpected notice entry for {name}")
            files[entry.name] = read_text(archive.extractfile(entry).read())
        if name == "webview2-com-sys":
            loader = archive.extractfile(f"{folder}/x64/WebView2LoaderStatic.lib").read()
            embedded["loader"] = digest(loader)
        if name == "libsqlite3-sys":
            sqlite = archive.extractfile(f"{folder}/sqlite3/sqlite3.c").read()
            if not re.search(rb'#define SQLITE_VERSION\s+"3\.55\.0"', sqlite):
                raise ValueError("Review bundled SQLite version")
            embedded["sqlite"] = digest(sqlite)
    return files


def component(name, version, checksum, ref, license_expression=None):
    result = {"type": "library", "name": name, "version": version, "bom-ref": ref,
              "hashes": [{"alg": "SHA-256", "content": checksum}]}
    if ref.startswith("pkg:"):
        result["purl"] = ref
    if license_expression:
        result["licenses"] = [{"expression": license_expression}]
    return result


def extra_components(archives, files, loader, sqlite):
    with zipfile.ZipFile(io.BytesIO(verified(archives / SDK, ARCHIVES[SDK]))) as sdk:
        if digest(sdk.read("build/native/x64/WebView2LoaderStatic.lib")) != loader:
            raise ValueError("WebView2 loader does not match SDK")
        for path in ("LICENSE.txt", "NOTICE.txt"):
            files[f"{SDK}/{path}"] = read_text(sdk.read(path))
    # The pinned NSIS distribution uses Windows-1252 for Modern UI 2.
    for source in (NSIS, PLUGIN):
        with zipfile.ZipFile(io.BytesIO(verified(archives / source, ARCHIVES[source]))) as z:
            for path in z.namelist():
                if path.endswith(("/COPYING", "/License.txt")) or path.startswith("LICENSE_"):
                    encoding = "cp1252" if source == NSIS else "utf-8-sig"
                    files[f"{source}/{path}"] = read_text(z.read(path), encoding)
    return [
        component("SQLite amalgamation (sqlite3.c)", "3.55.0", sqlite, "sqlite"),
        component("WebView2LoaderStatic.lib (x64)", "1.0.3800.47", loader, "loader"),
        component("NSIS", "3.13", ARCHIVES[NSIS], "nsis"),
        component("nsis_tauri_utils", "0.6.1", ARCHIVES[PLUGIN], "nsis-utils",
                  "MIT OR Apache-2.0"),
    ]


def notice_document(rows, files):
    lines = [
        "Mistport SSH | Windows x64 | Native third-party notices",
        "Includes Cargo build and test dependencies. Source archives are linked below.",
        "MPL-2.0 sources are available unchanged at the listed crate download URLs.",
        "SQLite 3.55.0 (bundled by libsqlite3-sys): https://sqlite.org/copyright.html",
        "WebView2 x64 static loader: Microsoft.Web.WebView2 1.0.3800.47",
        "Installer: NSIS 3.13 and nsis_tauri_utils 0.6.1", "",
    ]
    for title, url, paths in rows:
        lines.extend((title, url, *[f"  {p}" for p in paths], ""))
    by_text = {}
    for path, text in sorted(files.items()):
        by_text.setdefault(text, []).append(path)
    for text, paths in by_text.items():
        lines.extend(("=" * 72, *paths, "", text, ""))
    return "\n".join(lines)


def inventory(archives):
    lock = tomllib.loads(verified(TAURI / "Cargo.lock", LOCK_SHA).decode())
    sums = {(p["name"], p["version"]): p["checksum"] for p in lock["package"]
            if p.get("source") == REGISTRY}
    graph = metadata()
    root = graph["resolve"]["root"]
    refs = {root: "client"}
    files = {
        "Apache-2.0": read_text(verified(
            CLIENT.parent / "LICENSE",
            "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30")),
        "webview2-rs/LICENSE": read_text(verified(
            CLIENT / "tools" / "webview2-rs-LICENSE.txt", "0dcf41516e608bbcb6cdc5229feb7b86fe4a643b85e7df251133c93408fdac73")),
    }
    components, rows, embedded = [], [], {}
    for package in sorted(graph["packages"], key=lambda p: (p["name"], p["version"])):
        name, version = package["name"], package["version"]
        if package["id"] == root:
            app = {"type": "application", "name": name, "version": version,
                   "bom-ref": "client", "description": f"Cargo graph for {TARGET} including "
                   "build and dev dependencies, embedded SQLite, loader and installer tools"}
            continue
        checksum = sums[name, version]
        contents = crate_files(package, checksum, embedded)
        files.update(contents)
        paths = sorted(contents) or [SUPPLEMENTS[name]]
        expression = re.sub(r"\s*/\s*", " OR ", package["license"])
        ref = f"pkg:cargo/{name}@{quote(version, safe='')}"
        refs[package["id"]] = ref
        url = f"https://crates.io/api/v1/crates/{name}/{version}/download"
        rows.append((f"{name} {version} | {expression}", url, paths))
        components.append(component(name, version, checksum, ref, expression))
    if any(path not in files for _, _, paths in rows for path in paths):
        raise ValueError("Missing supplemental license")
    if len(components) != 326 or len(refs) != len(graph["resolve"]["nodes"]):
        raise ValueError("Review the Windows dependency graph")
    components.extend(extra_components(archives, files, **embedded))
    edges = {refs[n["id"]]: {refs[d] for d in n["dependencies"]}
             for n in graph["resolve"]["nodes"]}
    edges["client"].update(("nsis", "nsis-utils"))
    for package in graph["packages"]:
        child = {"libsqlite3-sys": "sqlite", "webview2-com-sys": "loader"}.get(package["name"])
        if child:
            edges[refs[package["id"]]].add(child)
    for key in ("sqlite", "loader", "nsis", "nsis-utils"):
        edges[key] = set()
    bom = {
        "bomFormat": "CycloneDX", "specVersion": "1.6", "version": 1,
        "metadata": {"component": app}, "components": components,
        "dependencies": [{"ref": key, "dependsOn": sorted(edges[key])} for key in sorted(edges)],
    }
    return {"THIRD-PARTY-native.txt": notice_document(rows, files),
            "native.cdx.json": json.dumps(bom, indent=2, ensure_ascii=False) + "\n"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archives", type=Path, default=os.environ.get("MISTPORT_ARCHIVES"),
                        help="reviewed SDK and NSIS archives (default MISTPORT_ARCHIVES)")
    parser.add_argument("--check", action="store_true", help="compare without writing")
    args = parser.parse_args()
    if not args.archives:
        parser.error("set MISTPORT_ARCHIVES or specify --archives")
    output = TAURI / "target" / "notices"
    documents = inventory(args.archives)
    if not output.resolve().is_relative_to(TAURI.resolve()):
        raise ValueError("Expected a local output directory")
    if not args.check:
        output.mkdir(parents=True, exist_ok=True)
    for name, text in documents.items():
        data = text.encode()
        path = output / name
        if args.check:
            verified(path, digest(data))
        else:
            if path.is_symlink() or (path.exists() and path.stat().st_nlink != 1):
                raise ValueError(f"Unexpected link for {name}")
            path.write_bytes(data)
        print(digest(data), name)


if __name__ == "__main__":
    main()
