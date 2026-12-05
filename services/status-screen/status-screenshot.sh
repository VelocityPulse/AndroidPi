#!/bin/sh
# Ask the status-screen daemon to render a frame and print the PNG path.
# The panel is not switched on.
set -e
out=/var/lib/status-screen/screenshot.png
rm -f "$out"
kill -USR1 "$(cat /run/status-screen.pid)"
for _ in $(seq 1 50); do
	if [ -s "$out" ]; then
		sleep 0.3  # let PIL finish writing
		echo "$out"
		exit 0
	fi
	sleep 0.2
done
echo "status-screenshot: no screenshot produced" >&2
exit 1
