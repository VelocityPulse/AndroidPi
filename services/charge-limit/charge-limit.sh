#!/bin/sh
# Keep the battery between CHARGE_LIMIT_LOW and CHARGE_LIMIT_HIGH percent on a
# phone that stays plugged in, using the Samsung sec_battery "slate mode"
# (1 = stop charging, 0 = allow charging).

BAT=/sys/class/power_supply/battery
HIGH="${CHARGE_LIMIT_HIGH:-55}"
LOW="${CHARGE_LIMIT_LOW:-45}"
INTERVAL="${CHARGE_LIMIT_INTERVAL:-60}"

log() { logger -t charge-limit "$*"; }

set_slate() {
	[ "$(cat "$BAT/batt_slate_mode")" = "$1" ] && return
	echo "$1" > "$BAT/batt_slate_mode"
	log "capacity $(cat "$BAT/capacity")%: batt_slate_mode=$1"
}

log "started, keeping battery between ${LOW}% and ${HIGH}%"
while true; do
	capacity="$(cat "$BAT/capacity")"
	if [ "$capacity" -ge "$HIGH" ]; then
		set_slate 1
	elif [ "$capacity" -le "$LOW" ]; then
		set_slate 0
	fi
	sleep "$INTERVAL"
done
