#!/usr/bin/env bash
# Takes the pictures of the app that are in docs/ui/images. Usage: make shots
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
bash tools/shots.sh docs/ui/images 1 wait:2500 move:5,60 shot:app-idle \
  click:270,618 move:5,60 shot:app-live click:950,362 \
  click:88,396 text:volume click:300,518 move:5,60 shot:app-mappings text: \
  click:155,396 move:5,60 shot:app-source click:214,396 move:5,60 shot:app-device \
  click:275,396 move:5,60 shot:app-settings
