#!/bin/sh
set -e

find_resource_dir() {
  for dir in \
    "/usr/lib/Singland" \
    "/usr/lib/singland" \
    "/usr/share/Singland" \
    "/usr/share/singland"
  do
    if [ -x "$dir/service/singland-service" ] && [ -f "$dir/sing-box/sing-box" ]; then
      echo "$dir"
      return 0
    fi
  done
  return 1
}

if RES_DIR="$(find_resource_dir)"; then
  EXTRA_ARGS=""
  if [ -d "$RES_DIR/geoip" ]; then
    EXTRA_ARGS="$EXTRA_ARGS --geoip-src $RES_DIR/geoip"
  fi
  if [ -d "$RES_DIR/geosite" ]; then
    EXTRA_ARGS="$EXTRA_ARGS --geosite-src $RES_DIR/geosite"
  fi
  # shellcheck disable=SC2086
  "$RES_DIR/service/singland-service" install \
    --singbox-src "$RES_DIR/sing-box/sing-box" \
    $EXTRA_ARGS \
    --default-config "$RES_DIR/config/default.json" || true
fi

exit 0
