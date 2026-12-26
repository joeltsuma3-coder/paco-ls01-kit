#!/usr/bin/env sh
OUT="${1:-paco_battery_log.csv}"
INTERVAL_S="${2:-60}"
EPOCH=0

[ -f "$OUT" ] || echo "ts_epoch_s,gate_epoch,capacity_pct,voltage_uv,temp_ddegc,status" > "$OUT"

while true; do
  TS="$(date +%s)"
  EPOCH=$((EPOCH + 1))
  BAT_DIR="/sys/class/power_supply/battery"
  CAP="$(cat "$BAT_DIR/capacity" 2>/dev/null || echo NA)"
  VOLT="$(cat "$BAT_DIR/voltage_now" 2>/dev/null || echo NA)"
  TEMP="$(cat "$BAT_DIR/temp" 2>/dev/null || echo NA)"
  STAT="$(cat "$BAT_DIR/status" 2>/dev/null || echo NA)"
  echo "$TS,$EPOCH,$CAP,$VOLT,$TEMP,$STAT" >> "$OUT"
  sleep "$INTERVAL_S"
done
