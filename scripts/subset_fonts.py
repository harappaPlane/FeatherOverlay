#!/usr/bin/env python3
"""Fetch/prepare OFL fonts for FeatherOverlay (`crates/ui-renderer`).

Downloads upstream OFL TrueType fonts (if not cached in `--cache-dir`) and writes
them into `assets/fonts/`:
  - Sora-Light.ttf            : clock digits (`0-9:`) subset
  - IBMPlexSansJP-Regular.ttf : full font (for i18n & arbitrary dynamic labels)
  - IBMPlexSansJP-Medium.ttf  : full font (Medium weight)

Usage:
    python scripts/subset_fonts.py
"""

from __future__ import annotations

import argparse
import pathlib
import shutil
import sys
import urllib.request

from fontTools.subset import Options, Subsetter, load_font, save_font
from fontTools.varLib.instancer import instantiateVariableFont

REPO_ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_OUT_DIR = REPO_ROOT / "assets" / "fonts"
DEFAULT_CACHE_DIR = REPO_ROOT / ".tasks" / "font-cache"

FONT_SPECS: list[dict[str, object]] = [
    {
        "out_name": "Sora-Light.ttf",
        "cache_name": "Sora-wght.ttf",
        "urls": [
            "https://raw.githubusercontent.com/google/fonts/main/ofl/sora/Sora%5Bwght%5D.ttf",
        ],
        "wght": 300,
        "chars_key": "sora",
    },
    {
        "out_name": "IBMPlexSansJP-Regular.ttf",
        "cache_name": "IBMPlexSansJP-Regular.ttf",
        "urls": [
            "https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexsansjp/IBMPlexSansJP-Regular.ttf",
        ],
        "wght": None,
        "chars_key": None,
    },
    {
        "out_name": "IBMPlexSansJP-Medium.ttf",
        "cache_name": "IBMPlexSansJP-Medium.ttf",
        "urls": [
            "https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexsansjp/IBMPlexSansJP-Medium.ttf",
        ],
        "wght": None,
        "chars_key": None,
    },
]

SORA_CHARS = " 0123456789:"


def download_font(filename: str, urls: list[str], cache_dir: pathlib.Path) -> pathlib.Path:
    cache_dir.mkdir(parents=True, exist_ok=True)
    cached = cache_dir / filename
    if cached.is_file() and cached.stat().st_size > 1024:
        return cached

    last_err: Exception | None = None
    for url in urls:
        try:
            print(f"[download] {filename} <- {url}")
            req = urllib.request.Request(url, headers={"User-Agent": "FeatherOverlay-FontSubset/1.0"})
            with urllib.request.urlopen(req, timeout=30) as resp:
                data = resp.read()
            if len(data) < 1024:
                raise RuntimeError(f"Downloaded file too small ({len(data)} bytes)")
            cached.write_bytes(data)
            return cached
        except Exception as err:  # noqa: BLE001
            last_err = err
            print(f"[warn] failed {url}: {err}", file=sys.stderr)

    raise RuntimeError(f"Unable to download {filename}: {last_err}")


def subset_ttf(src: pathlib.Path, dst: pathlib.Path, chars: str, wght: int | None) -> None:
    options = Options()
    options.layout_features = ["kern"]
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    options.drop_tables += ["DSIG"]
    options.hinting = False

    font = load_font(str(src), options)
    if wght is not None and "fvar" in font:
        font = instantiateVariableFont(font, {"wght": wght}, inplace=True)

    subsetter = Subsetter(options=options)
    subsetter.populate(text=chars)
    subsetter.subset(font)

    dst.parent.mkdir(parents=True, exist_ok=True)
    save_font(font, str(dst), options)
    font.close()

    size_kb = dst.stat().st_size / 1024.0
    print(f"[subset] {dst.name}: {len(chars)} chars -> {size_kb:.1f} KB")


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate subsetted OFL fonts for ui-renderer.")
    parser.add_argument("--out-dir", type=pathlib.Path, default=DEFAULT_OUT_DIR)
    parser.add_argument("--cache-dir", type=pathlib.Path, default=DEFAULT_CACHE_DIR)
    parser.add_argument(
        "--sora-weight",
        type=int,
        choices=(300, 400),
        default=300,
        help="Weight instance for Sora clock digits (300=Light default, 400=Regular).",
    )
    args = parser.parse_args()

    char_sets = {
        "sora": SORA_CHARS,
    }

    for spec in FONT_SPECS:
        cache_name = str(spec["cache_name"])
        out_name = str(spec["out_name"])
        urls = list(spec["urls"])  # type: ignore[arg-type]
        chars_key = spec["chars_key"]
        src = download_font(cache_name, urls, args.cache_dir)
        dst = args.out_dir / out_name
        if chars_key is None:
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, dst)
            size_kb = dst.stat().st_size / 1024.0
            print(f"[copy]   {dst.name}: full font -> {size_kb:.1f} KB")
        else:
            wght = args.sora_weight if chars_key == "sora" else (
                spec["wght"] if isinstance(spec["wght"], int) else None
            )
            subset_ttf(src, dst, char_sets[str(chars_key)], wght)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
