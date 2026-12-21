#!/usr/bin/env python3
"""Generate minimal OFL font subsets for FeatherOverlay (`crates/ui-renderer`).

Downloads upstream OFL TrueType fonts (if not cached in `--cache-dir`) and
subsets them with `fontTools.subset` into `assets/fonts/`:
  - Sora-Light.ttf            : clock digits (`0-9:`)
  - IBMPlexSansJP-Regular.ttf : ASCII + Japanese UI labels / weekdays / symbols
  - IBMPlexSansJP-Medium.ttf  : same character set in Medium weight

Usage:
    python scripts/subset_fonts.py
"""

from __future__ import annotations

import argparse
import pathlib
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
        "chars_key": "ibm_plex",
    },
    {
        "out_name": "IBMPlexSansJP-Medium.ttf",
        "cache_name": "IBMPlexSansJP-Medium.ttf",
        "urls": [
            "https://raw.githubusercontent.com/google/fonts/main/ofl/ibmplexsansjp/IBMPlexSansJP-Medium.ttf",
        ],
        "wght": None,
        "chars_key": "ibm_plex",
    },
]

SORA_CHARS = " 0123456789:"

ASCII_PRINTABLE = "".join(chr(c) for c in range(0x20, 0x7F))
JP_UI_CHARS = (
    # Weekdays & date/time
    "日月火水木金土年月日週時分秒"
    # Battery & devices & toast
    "充電中低残量バッテリーデバイス右手左手頭コントローラトラッカー接続未待機低下通知警告"
    # QuickSettings (5 rows) & Wrist navigation
    "簡易設定戻るテーマ透明度を下げる画面サイズキーボード配列装着腕標準拡大縮小左右開閉有効無効"
    # Desktop bar & Window settings & Picker
    "操作ロック解除ウィンドウモニター選択フレームレート透過度削除追加表示非表示正面リセット整列固定"
    # Keyboard JIS labels & common UI terms
    "半全変換無漢字英数空白確認キャンセル完了保存読込更新失敗異常状態現在切替自動手動"
    # Arrows, punctuation, geometric symbols
    "←↑→↓↔×÷±°・…「」『』（）％！？〜－＋＝●○▲▼◀▶　、。"
)
IBM_PLEX_CHARS = "".join(sorted(set(ASCII_PRINTABLE + JP_UI_CHARS)))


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
        "ibm_plex": IBM_PLEX_CHARS,
    }

    for spec in FONT_SPECS:
        cache_name = str(spec["cache_name"])
        out_name = str(spec["out_name"])
        urls = list(spec["urls"])  # type: ignore[arg-type]
        wght = args.sora_weight if spec["chars_key"] == "sora" else (
            spec["wght"] if isinstance(spec["wght"], int) else None
        )
        chars = char_sets[str(spec["chars_key"])]
        src = download_font(cache_name, urls, args.cache_dir)
        dst = args.out_dir / out_name
        subset_ttf(src, dst, chars, wght)

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
