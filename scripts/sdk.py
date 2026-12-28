"""Finds Cargo's checkout of the SDK commit that watch/Cargo.toml pins, for its Python modules (MIT)."""

import json
import pathlib
import subprocess
import sys

WATCH = pathlib.Path(__file__).parent.parent / "watch"


def load():
    """Makes `wp2apps` importable: the SDK's own code for icons and packages, which its loader was tested with."""
    metadata = subprocess.run(["cargo", "metadata", "--locked", "--format-version", "1"], cwd=WATCH, check=True, stdout=subprocess.PIPE)
    manifest = next(p["manifest_path"] for p in json.loads(metadata.stdout)["packages"] if p["name"] == "cmf-wp2-app")
    sys.path.insert(0, str(pathlib.Path(manifest).parents[2] / "src"))
