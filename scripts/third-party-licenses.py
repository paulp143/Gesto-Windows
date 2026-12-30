"""Writes the license texts of all third-party crates in the Windows programs into one file. The
notices of the Rust standard library are copied next to it.

Usage: python scripts/third-party-licenses.py OUTPUT

It needs cargo and the crate sources, which cargo downloads by itself. It fails for a crate whose
license cannot be shown, so that no release leaves one out.
"""

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

TARGETS = ("x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc")
PROGRAMS = ("gesto", "gesto-settings", "gesto-update")
LICENSE_FILE = re.compile(r"(licen[sc]e|unlicense|copying|copyright|notice)", re.IGNORECASE)
RUST_LIBRARY = "RUST-LIBRARY-LICENSES.html"
RULE = "=" * 80


def shipped_crates(target):
    """The third-party packages that end up in the programs, without build and test tools."""
    command = ["cargo", "metadata", "--format-version", "1", "--locked"]
    output = subprocess.run(
        [*command, "--filter-platform", target], check=True, stdout=subprocess.PIPE
    ).stdout
    metadata = json.loads(output)
    packages = {package["id"]: package for package in metadata["packages"]}
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    open_ids = [
        id for id in metadata["workspace_members"] if packages[id]["name"] in PROGRAMS
    ]
    if len(open_ids) != len(PROGRAMS):
        sys.exit(f"error: the workspace does not have all of {', '.join(PROGRAMS)}")
    seen = set()
    while open_ids:
        id = open_ids.pop()
        if id in seen:
            continue
        seen.add(id)
        for dependency in nodes[id]["deps"]:
            # A normal dependency has no kind.
            if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
                open_ids.append(dependency["pkg"])
    # Crates of this workspace have no source.
    return {id: packages[id] for id in seen if packages[id]["source"]}


def license_texts(package):
    """All license files of a crate, also those of code it has copied into a subfolder.

    Returns the texts and whether the root folder of the crate has a license file.
    """
    folder = Path(package["manifest_path"]).parent
    files = sorted(
        file for file in folder.rglob("*") if file.is_file() and LICENSE_FILE.match(file.name)
    )
    texts = [file.read_text(encoding="utf-8").strip() for file in files]
    # A notice alone is not a license.
    in_root = any(
        text and file.parent == folder and not re.match("copyright|notice", file.name, re.IGNORECASE)
        for file, text in zip(files, texts)
    )
    return [text for text in texts if text], in_root


def can_use_apache(license):
    """Whether the Apache License 2.0 alone is enough: the only license or one of the choices."""
    return "Apache-2.0" in re.split(r" OR |/", license or "")


def copy_rust_library_licenses(folder):
    """The notices of the Rust standard library, which cargo metadata does not know."""
    sysroot = subprocess.run(
        ["rustc", "--print", "sysroot"], check=True, stdout=subprocess.PIPE, text=True
    ).stdout.strip()
    source = Path(sysroot) / "share" / "doc" / "rust" / "COPYRIGHT-library.html"
    shutil.copyfile(source, folder / RUST_LIBRARY)


def main():
    crates = {}
    for target in TARGETS:
        crates.update(shipped_crates(target))

    # Many crates share a text. Each text appears once, below the crates it belongs to.
    users = {}
    without_text = []
    for package in sorted(crates.values(), key=lambda package: (package["name"], package["version"])):
        name = f"{package['name']} {package['version']} ({package['license']})"
        texts, in_root = license_texts(package)
        for text in texts:
            users.setdefault(text, []).append(name)
        if not in_root:
            # The text of the Apache License 2.0 is in LICENSE.txt, for Gesto itself.
            if not can_use_apache(package["license"]):
                sys.exit(f"error: {name} has no license file")
            without_text.append(f"{name}, {package['repository']}")

    parts = [
        "Gesto contains the following third-party software.",
        f"The licenses of the Rust standard library are in {RUST_LIBRARY}.\n\n"
        "The crates in this list are used under the Apache License 2.0. Its text is in LICENSE.txt.\n\n"
        + "\n".join(without_text),
    ]
    parts += ["\n".join(names) + "\n\n" + text for text, names in users.items()]
    output = f"\n\n{RULE}\n\n".join(parts) + "\n"
    target = Path(sys.argv[1])
    target.write_text(output, encoding="utf-8", newline="\r\n")
    copy_rust_library_licenses(target.parent)
    print(f"{len(crates)} crates, {len(users)} license texts, {len(without_text)} without a file")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main()
