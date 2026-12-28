#!/data/data/com.termux/files/usr/bin/bash
OUT="${OUT:-samsung_a07_telemetry.csv}"
INTERVAL_S="${INTERVAL_S:-5}"
EPOCH=0
[ -f "$OUT" ] || echo "ts_epoch_s,gate_epoch,capacity_pct,voltage_mv,temp_c,status" > "$OUT"
while true; do
  TS="$(date +%s)"
  EPOCH=$((EPOCH + 1))
  JSON="$(termux-battery-status)"
  CAP="$(echo "$JSON" | jq -r '.percentage')"
  VOLT="$(echo "$JSON" | jq -r '.voltage')"
  TEMP="$(echo "$JSON" | jq -r '.temperature')"
  STAT="$(echo "$JSON" | jq -r '.status')"
  echo "$TS,$EPOCH,$CAP,$VOLT,$TEMP,$STAT" >> "$OUT"
  sleep "$INTERVAL_S"
done
