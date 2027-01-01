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

if [ -L "/usr/local/bin/singland-ctl" ]; then
  CTL_TARGET="$(readlink "/usr/local/bin/singland-ctl" 2>/dev/null || true)"
  case "$CTL_TARGET" in
    /usr/lib/Singland/ctl/singland-ctl|/usr/lib/singland/ctl/singland-ctl|/usr/share/Singland/ctl/singland-ctl|/usr/share/singland/ctl/singland-ctl)
      rm -f /usr/local/bin/singland-ctl || true
      ;;
  esac
fi

exit 0
