#!/bin/sh
set -e

# Skip removal on package upgrades:
# - Debian/Ubuntu passes "upgrade" as $1
# - RPM passes remaining package count >= 1 as $1
if [ "$1" = "upgrade" ] || [ "$1" = "1" ]; then
  exit 0
fi

if [ -x "/usr/local/lib/singland/singland-service" ]; then
  "/usr/local/lib/singland/singland-service" uninstall || true
fi

exit 0
