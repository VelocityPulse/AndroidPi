#!/usr/bin/python3
"""Keep the Samsung decon framebuffer on screen.

The downstream decon driver only pushes the framebuffer to the panel when a
client calls FBIOPAN_DISPLAY. Generic fbdev clients (Xorg fbdev, pbsplash...)
never pan, so their drawing stays invisible. This daemon pans periodically so
whatever is in /dev/fb0 gets displayed.
"""
import fcntl
import os
import time

FBIOGET_VSCREENINFO = 0x4600
FBIOPAN_DISPLAY = 0x4606
BLANK = "/sys/class/graphics/fb0/blank"
INTERVAL = float(os.environ.get("FB_REFRESH_INTERVAL", "0.05"))


def screen_is_on():
    # Panning a blanked decon blocks or fails, so skip it while blanked.
    try:
        with open(BLANK) as f:
            return f.read().strip() in ("", "0")
    except OSError:
        return True


def main():
    with open("/dev/fb0", "r+b", buffering=0) as fb:
        vinfo = bytearray(160)
        fcntl.ioctl(fb, FBIOGET_VSCREENINFO, vinfo)
        while True:
            if screen_is_on():
                try:
                    fcntl.ioctl(fb, FBIOPAN_DISPLAY, vinfo)
                except OSError:
                    time.sleep(1)
            time.sleep(INTERVAL)


if __name__ == "__main__":
    main()
