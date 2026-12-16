#!/bin/zsh
# Download the Noto fonts (SIL Open Font License) that build_fonts.py packs.
# Each file comes from the commit that font-sets.toml pins, and must have the
# SHA-256 hash that the same file gives. A file that is there with the right
# hash is kept. Needs python3 3.11 or later, to read the TOML file.
set -eu
here=${0:A:h}
dir=$here/download
mkdir -p "$dir"
python3 - "$here/font-sets.toml" <<'PY' | while read -r file url sha; do
import sys, tomllib
for s in tomllib.load(open(sys.argv[1], "rb"))["scripts"].values():
    print(s["file"], s["url"], s["sha256"])
PY
  dest=$dir/$file
  if [[ -f $dest && $(shasum -a 256 "$dest" | cut -d' ' -f1) == "$sha" ]]; then
    print "kept    $file"
    continue
  fi
  curl -sfL -o "$dest.part" "$url" || { print "download failed: $url"; exit 1; }
  got=$(shasum -a 256 "$dest.part" | cut -d' ' -f1)
  if [[ $got != "$sha" ]]; then
    rm -f "$dest.part"
    print "wrong hash for $file: got $got, font-sets.toml gives $sha"
    exit 1
  fi
  mv "$dest.part" "$dest"
  print "fetched $file"
done
