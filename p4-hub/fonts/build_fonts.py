"""Pack one font set into one font file for the board and the simulator.

Usage: build_fonts.py [--set NAME] [--list] [SRC_DIR] [OUT_DIR]

font-sets.toml, beside this script, names the scripts of each set and the font
file of each script. SRC_DIR holds the downloads of fetch.sh (default:
download). The output is OUT_DIR/fonts-NAME.bin (default: this folder).

The file format (version 2, numbers little-endian) is the one
p4-hub/base/src/fonts.rs reads:
  0   magic "P4FT"
  4   u32 format version
  8   u32 length of the whole file
  12  u32 CRC-32 (zlib) of the bytes from offset 16 to the end
  16  u32 font count
  20  16-byte name of the font set, padded with zeros
  36  one entry for each font: u32 offset, u32 length, 16-byte script name
      the font files, each padded to 4 bytes
"""
import argparse
import hashlib
import struct
import sys
import tomllib
import zlib
from pathlib import Path

FORMAT_VERSION = 2
HEADER = 36
ENTRY = 24
NAME = 16
here = Path(__file__).resolve().parent


def gb2312_level_1():
    chars = set()
    for hi in range(0xB0, 0xD8):
        for lo in range(0xA1, 0xFF):
            try:
                chars.add(ord(bytes([hi, lo]).decode("gb2312")))
            except UnicodeDecodeError:
                pass
    # CJK punctuation and the full-width forms.
    return chars | set(range(0x3000, 0x3040)) | set(range(0xFF00, 0xFFF0))


def emoji_main():
    return (
        set(range(0x1F300, 0x1F650))
        | set(range(0x1F680, 0x1F700))
        | set(range(0x1F900, 0x1FA00))
        | set(range(0x2600, 0x27C0))
    )


SUBSETS = {"gb2312-level-1": gb2312_level_1, "emoji-main": emoji_main}


def cut(path, unicodes, dest):
    """Write to dest a copy of the font with only the given characters."""
    from fontTools import subset
    from fontTools.ttLib import TTFont
    from fontTools.varLib import instancer

    font = TTFont(path)
    if "fvar" in font:
        font = instancer.instantiateVariableFont(font, {"wght": 400})
    opts = subset.Options()
    opts.layout_features = ["*"]
    opts.name_IDs = ["*"]
    opts.notdef_outline = True
    s = subset.Subsetter(opts)
    s.populate(unicodes=unicodes)
    s.subset(font)
    font.save(dest)
    return dest


def name_field(name, what):
    raw = name.encode()
    if not raw or len(raw) > NAME or b"\0" in raw:
        sys.exit(f"{what} name {name!r} must be 1 to {NAME} bytes long, with no zero byte")
    return raw.ljust(NAME, b"\0")


def pack(set_name, fonts):
    """fonts: a list of (script name, font bytes)."""
    offset = HEADER + ENTRY * len(fonts)
    entries, blobs = [], []
    for name, data in fonts:
        entries.append(struct.pack("<II", offset, len(data)) + name_field(name, "script"))
        padded = data + b"\0" * (-len(data) % 4)
        blobs.append(padded)
        offset += len(padded)
    body = struct.pack("<I", len(fonts)) + name_field(set_name, "set") + b"".join(entries) + b"".join(blobs)
    head = b"P4FT" + struct.pack("<II", FORMAT_VERSION, 16 + len(body))
    return head + struct.pack("<I", zlib.crc32(body)) + body


def main():
    ap = argparse.ArgumentParser(description="Pack one font set into one font file.")
    ap.add_argument("--set", default="default", dest="set_name", help="the font set to pack (default: default)")
    ap.add_argument("--list", action="store_true", help="list the sets and scripts, then stop")
    ap.add_argument("src", nargs="?", default=here / "download", type=Path)
    ap.add_argument("out", nargs="?", default=here, type=Path)
    args = ap.parse_args()

    conf = tomllib.loads((here / "font-sets.toml").read_text())
    sets, scripts = conf["sets"], conf["scripts"]
    if args.list:
        for name, members in sets.items():
            print(f"set {name}: {', '.join(members)}")
        for name, s in scripts.items():
            print(f"script {name}: {s['covers']}")
        return
    if args.set_name not in sets:
        sys.exit(f"no font set {args.set_name!r} in font-sets.toml; sets: {', '.join(sets)}")

    work = here / "subset"
    fonts = []
    for script in sets[args.set_name]:
        if script not in scripts:
            sys.exit(f"set {args.set_name!r} names the script {script!r}, which font-sets.toml does not define")
        s = scripts[script]
        path = args.src / s["file"]
        if not path.is_file():
            sys.exit(f"{path} is missing: run fetch.sh")
        if hashlib.sha256(path.read_bytes()).hexdigest() != s["sha256"]:
            sys.exit(f"{path} does not have the hash in font-sets.toml: run fetch.sh")
        if "subset" in s:
            work.mkdir(exist_ok=True)
            path = cut(path, SUBSETS[s["subset"]](), work / f"{script}{path.suffix}")
        data = path.read_bytes()
        fonts.append((script, data))
        print(f"{script:11s} {len(data):>9,d} bytes  {s['covers']}")

    args.out.mkdir(parents=True, exist_ok=True)
    out = args.out / f"fonts-{args.set_name}.bin"
    out.write_bytes(pack(args.set_name, fonts))
    print(f"set {args.set_name}: {out.stat().st_size:,d} bytes -> {out}")


if __name__ == "__main__":
    main()
