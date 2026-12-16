"""Build the font blob for the P4 script test (RT-6 proof P-1).

Subsets the Chinese font to GB2312 level 1 (3,755 common characters) and the
emoji font to the main emoji blocks, then packs all fonts into one file:
magic "P4FT", u32 count, then per font (u32 offset, u32 size, 16-byte name),
then the font bytes, each 4-byte aligned. Usage: build_fonts.py SRC_DIR OUT_FILE
"""
import struct, sys
from pathlib import Path
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

src, out = Path(sys.argv[1]), Path(sys.argv[2])
work = out.parent / "subset"
work.mkdir(exist_ok=True)

def do_subset(path, unicodes, dest):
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

gb_level1 = set()
for hi in range(0xB0, 0xD8):
    for lo in range(0xA1, 0xFF):
        try:
            gb_level1.add(ord(bytes([hi, lo]).decode("gb2312")))
        except UnicodeDecodeError:
            pass
cjk_extra = set(range(0x3000, 0x3040)) | set(range(0xFF00, 0xFFF0))
emoji = set(range(0x1F300, 0x1F650)) | set(range(0x1F680, 0x1F700)) | set(range(0x1F900, 0x1FA00)) | set(range(0x2600, 0x27C0))

fonts = [
    ("latin", src / "NotoSans-Regular.ttf"),
    ("hebrew", src / "NotoSansHebrew-Regular.ttf"),
    ("arabic", src / "NotoSansArabic-Regular.ttf"),
    ("devanagari", src / "NotoSansDevanagari-Regular.ttf"),
    ("cjk", do_subset(src / "NotoSansSC-Regular.otf", gb_level1 | cjk_extra, work / "NotoSansSC-gb1.otf")),
    ("emoji", do_subset(src / "NotoEmoji.ttf", emoji, work / "NotoEmoji-sub.ttf")),
]
header = 8 + 24 * len(fonts)
blobs, entries, offset = [], [], header
for name, path in fonts:
    data = Path(path).read_bytes()
    entries.append(struct.pack("<II16s", offset, len(data), name.encode()))
    pad = (-len(data)) % 4
    blobs.append(data + b"\0" * pad)
    offset += len(data) + pad
    print(f"{name:11s} {len(data):>9,d} bytes  {Path(path).name}")
out.write_bytes(b"P4FT" + struct.pack("<I", len(fonts)) + b"".join(entries) + b"".join(blobs))
print(f"total {out.stat().st_size:,d} bytes -> {out}")
