#!/usr/bin/env sh
# Re-render the Duality mockups (src/*.html -> ../*.png) with headless Chrome.
set -e
cd "$(dirname "$0")"
for f in *.html; do
  google-chrome --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
    --window-size=1600,1000 --virtual-time-budget=2000 \
    --screenshot="$PWD/../${f%.html}.png" "file://$PWD/$f"
done
