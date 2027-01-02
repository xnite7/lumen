#!/usr/bin/env bash
# From 15 December to 1 January the computers' builds get the Christmas icon (desktop/resources/christmas). Christmas ends
# on the 2nd, but what's built that day is worn long after it.
# DRESS=yes or no decides it by hand.
set -e
cd "$(dirname "$0")/.."
d=$((10#$(TZ=Asia/Dubai date +%m%d)))
if [ "$DRESS" = no ] || { [ "$DRESS" != yes ] && [ $d -lt 1215 ] && [ $d -gt 101 ]; }; then echo "the everyday icon"; exit 0; fi
cd desktop/resources
cp christmas/couch.ico couch.ico
cp christmas/package/*.png package/
cp christmas/tiles/*.png tiles/
cp christmas/mac/icon-1024.png mac/icon-1024.png
echo "the Christmas icon"
