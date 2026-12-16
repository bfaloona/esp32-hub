#!/bin/zsh
# Download the Noto fonts (SIL Open Font License) that build_fonts.py packs.
set -e
dir=${0:A:h}/download
mkdir -p "$dir"
base=https://github.com/notofonts/notofonts.github.io/raw/main/fonts
for f in NotoSans/hinted/ttf/NotoSans-Regular.ttf \
         NotoSansHebrew/hinted/ttf/NotoSansHebrew-Regular.ttf \
         NotoSansArabic/hinted/ttf/NotoSansArabic-Regular.ttf \
         NotoSansDevanagari/hinted/ttf/NotoSansDevanagari-Regular.ttf; do
  curl -sfL -o "$dir/${f:t}" "$base/$f"
done
curl -sfL -o "$dir/NotoSansSC-Regular.otf" https://github.com/notofonts/noto-cjk/raw/main/Sans/SubsetOTF/SC/NotoSansSC-Regular.otf
curl -sfL -o "$dir/NotoEmoji.ttf" "https://github.com/google/fonts/raw/main/ofl/notoemoji/NotoEmoji%5Bwght%5D.ttf"
