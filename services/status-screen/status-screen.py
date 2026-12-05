#!/usr/bin/python3
"""Status screen for a headless phone server (Samsung decon framebuffer).

- The panel stays off. A button press (or touch, if the driver reports it
  while blanked) wakes it up; it sleeps again after SCREEN_TIMEOUT seconds
  without input, or at once on a power-button press.
- While awake it redraws every REFRESH seconds. History (battery, CPU load,
  temperature) is sampled every HISTORY_STEP seconds, even with the panel off.
- SIGUSR1 renders a frame (without lighting the panel) and saves it as a PNG
  to SCREENSHOT, so the layout can be checked remotely:
      kill -USR1 "$(cat /run/status-screen.pid)"

The decon driver only shows the framebuffer after FBIOPAN_DISPLAY, so every
frame is followed by a pan.
"""
import collections
import fcntl
import json
import mmap
import os
import pwd
import select
import shutil
import signal
import socket
import struct
import subprocess
import time

from PIL import Image, ImageDraw, ImageFont

SCREEN_TIMEOUT = float(os.environ.get("SCREEN_TIMEOUT", "30"))
BRIGHTNESS = os.environ.get("SCREEN_BRIGHTNESS", "120")
# Before going to sleep the panel dims for SCREEN_DIM_BEFORE seconds and shows
# a countdown; any touch or key press restores it and restarts the timer.
DIM_BEFORE = float(os.environ.get("SCREEN_DIM_BEFORE", "10"))
DIM_BRIGHTNESS = os.environ.get("SCREEN_DIM_BRIGHTNESS", "25")
REFRESH = 2.0
HISTORY_STEP = 60.0
HISTORY_LEN = 360  # 6 hours at one sample per minute
CHARGE_LOW = int(os.environ.get("CHARGE_LIMIT_LOW", "45"))
CHARGE_HIGH = int(os.environ.get("CHARGE_LIMIT_HIGH", "55"))
SERVICES = os.environ.get("SCREEN_SERVICES", "sshd networkmanager charge-limit").split()
INPUT_NAMES = ("gpio_keys", "sec_touchscreen")
WIFI_IF = "wlan0"
PIDFILE = "/run/status-screen.pid"
SCREENSHOT = "/var/lib/status-screen/screenshot.png"  # page 1; page 2 -> screenshot-2.png
HISTORY_FILE = "/var/lib/status-screen/history.json"

BAT = "/sys/class/power_supply/battery"
FB_SYS = "/sys/class/graphics/fb0"
BACKLIGHT = "/sys/class/backlight/panel/brightness"
FBIOGET_VSCREENINFO = 0x4600
FBIOPAN_DISPLAY = 0x4606
EVENT_FORMAT = "llHHi"  # struct input_event on 64-bit
EVENT_SIZE = struct.calcsize(EVENT_FORMAT)
EV_KEY, EV_ABS = 1, 3
KEY_POWER, KEY_VOLUMEUP, KEY_VOLUMEDOWN = 116, 115, 114
BTN_TOUCH = 330
ABS_MT_POSITION_X, ABS_MT_POSITION_Y, ABS_MT_TRACKING_ID = 0x35, 0x36, 0x39
LONG_PRESS = 2.5  # seconds on the power button to open the power menu
TAP_MAX = 30  # pixels of movement still counted as a tap
MENU_TIMEOUT = 20.0  # the power menu closes itself after this idle time
EVIOCGABS = lambda code: 0x80184540 + code  # _IOR('E', 0x40 + code, struct input_absinfo)
SWIPE_MIN = 0.18  # fraction of the screen width
PAGES = 2
CLK_TCK = os.sysconf("SC_CLK_TCK")

# User-facing text (French).
TEXT = {
    "battery": "Batterie",
    "network": "Réseau",
    "system": "Système",
    "services": "Services",
    "charging": "En charge",
    "discharging": "Sur batterie",
    "paused": "Charge en pause",
    "full": "Pleine",
    "limit": "Plage {low}–{high} %",
    "no_wifi": "Wi-Fi non connecté",
    "cpu": "Processeur ({cpus} cœurs)",
    "cpu_temp": "CPU",
    "temps": "Températures",
    "t_big": "Gros cœurs",
    "t_little": "Petits cœurs",
    "t_gpu": "GPU",
    "t_battery": "Batterie",
    "memory": "Mémoire",
    "disk": "Disque {mount}",
    "up": "allumé depuis {uptime}",
    "free": "{free} libres",
    "history": "6 dernières heures",
    "updated": "Mis à jour à {time}",
    "hint": "Glisser : page · Appui long : alimentation",
    "power_menu": "Alimentation",
    "power_menu_help": "Touchez un choix, ou volume puis marche/arrêt",
    "poweroff": "Éteindre",
    "reboot": "Redémarrer",
    "cancel": "Annuler",
    "poweroff_now": "Extinction en cours…",
    "reboot_now": "Redémarrage en cours…",
    "reboot_wait": "Le serveur revient dans environ 4 minutes",
    "poweroff_wait": "Maintenir marche/arrêt pour rallumer",
    "sleep_soon": "Veille dans {seconds} s · touchez pour rester",
    "processes": "Processus",
    "cores": "Cœurs",
    "memory_swap": "Mémoire et swap",
    "swap": "Swap",
    "swap_off": "désactivé",
    "tasks": "{total} processus · {running} actifs",
    "col_pid": "PID",
    "col_user": "UTIL.",
    "col_cpu": "CPU%",
    "col_mem": "MÉM",
    "col_cmd": "COMMANDE",
    "days": "j",
}
WEEKDAYS = ["Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi", "Dimanche"]
MONTHS = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet",
          "août", "septembre", "octobre", "novembre", "décembre"]

FONT_DIR = "/usr/share/fonts/dejavu"
BG = (10, 13, 20)
CARD = (22, 28, 40)
TRACK = (40, 48, 64)
FG = (232, 236, 242)
DIM = (128, 140, 158)
ACCENT = (96, 165, 250)
OK = (74, 222, 128)
WARN = (251, 191, 36)
BAD = (248, 113, 113)
BAND = (34, 70, 52)

W_MARGIN = 28
GAP = 16  # vertical space between cards
ROW = 58  # height of one metric row
CARD_PAD = 24
RADIUS = 22


# ---------------------------------------------------------------- helpers

def read(path, default=""):
    try:
        with open(path) as f:
            return f.read().strip()
    except OSError:
        return default


def write(path, value):
    try:
        with open(path, "w") as f:
            f.write(value)
    except OSError:
        pass


def run(*cmd):
    try:
        return subprocess.run(cmd, capture_output=True, text=True, timeout=3).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def to_int(text, default=0):
    try:
        return int(text)
    except (TypeError, ValueError):
        return default


def human_bytes(n):
    for unit in ("o", "Ko", "Mo", "Go", "To"):
        if n < 1024 or unit == "To":
            return f"{n:.0f} {unit}" if unit in ("o", "Ko") else f"{n:.1f} {unit}".replace(".", ",")
        n /= 1024


def find_inputs():
    """Return [(path, name)] for the buttons and the touchscreen."""
    devices, name = [], None
    for line in read("/proc/bus/input/devices").splitlines():
        if line.startswith("N: Name="):
            name = line.split("=", 1)[1].strip('"')
        elif line.startswith("H: Handlers=") and name in INPUT_NAMES:
            devices += [("/dev/input/" + h, name) for h in line.split("=", 1)[1].split() if h.startswith("event")]
    return devices


class Touch:
    """Turns multitouch events into gestures.

    feed() returns None, ("swipe", -1 | +1) for a horizontal swipe, or
    ("tap", x, y) in screen pixels when the finger lifts without moving.
    """

    def __init__(self, fd, screen_width, screen_height):
        self.scale = [self.axis_scale(fd, ABS_MT_POSITION_X, screen_width),
                      self.axis_scale(fd, ABS_MT_POSITION_Y, screen_height)]
        self.width = screen_width
        self.start = [None, None]
        self.last = [None, None]

    @staticmethod
    def axis_scale(fd, code, size):
        try:
            info = bytearray(24)
            fcntl.ioctl(fd, EVIOCGABS(code), info)
            maximum = struct.unpack_from("6i", info)[2]
            return size / (maximum + 1) if maximum > 0 else 1.0
        except OSError:
            return 1.0

    def feed(self, ev_type, code, value):
        if ev_type == EV_ABS and code in (ABS_MT_POSITION_X, ABS_MT_POSITION_Y):
            axis = 0 if code == ABS_MT_POSITION_X else 1
            pos = value * self.scale[axis]
            if self.start[axis] is None:
                self.start[axis] = pos
            self.last[axis] = pos
            return None
        if (ev_type == EV_ABS and code == ABS_MT_TRACKING_ID and value == -1) or \
                (ev_type == EV_KEY and code == BTN_TOUCH and value == 0):
            gesture = None
            if None not in self.start and None not in self.last:
                dx = self.last[0] - self.start[0]
                dy = self.last[1] - self.start[1]
                if abs(dx) >= self.width * SWIPE_MIN and abs(dx) > abs(dy):
                    gesture = ("swipe", 1 if dx > 0 else -1)
                elif abs(dx) <= TAP_MAX and abs(dy) <= TAP_MAX:
                    gesture = ("tap", self.last[0], self.last[1])
            self.start = [None, None]
            self.last = [None, None]
            return gesture
        return None


def thermal(zone_type):
    base = "/sys/class/thermal"
    for zone in sorted(os.listdir(base)):
        if read(f"{base}/{zone}/type") == zone_type:
            return to_int(read(f"{base}/{zone}/temp")) / 1000
    return None


# ---------------------------------------------------------------- data

class Monitor:
    """Collects the current status and keeps a short history."""

    def __init__(self):
        self.history = {k: collections.deque(maxlen=HISTORY_LEN) for k in ("battery", "cpu", "cpu_temp")}
        self.last_sample = 0.0
        self.last_net = None
        self.last_cpu = None
        self.cpu_percent = 0.0
        self.cpu_window = None
        self.load_history()

    def load_history(self):
        """Reload the saved history, padding the time spent off with gaps."""
        try:
            with open(HISTORY_FILE) as f:
                saved = json.load(f)
        except (OSError, ValueError):
            return
        missed = int((time.time() - saved.get("saved_at", 0)) // HISTORY_STEP)
        if missed >= HISTORY_LEN:
            return
        for key, values in saved.get("series", {}).items():
            if key in self.history:
                self.history[key].extend(values)

    def save_history(self):
        os.makedirs(os.path.dirname(HISTORY_FILE), exist_ok=True)
        data = {"saved_at": time.time(), "series": {k: list(v) for k, v in self.history.items()}}
        with open(HISTORY_FILE + ".tmp", "w") as f:
            json.dump(data, f)
        os.replace(HISTORY_FILE + ".tmp", HISTORY_FILE)

    def cpu_usage(self):
        """CPU busy percentage since the previous call (load average is useless
        on this kernel: idle kernel threads in D state push it above 20)."""
        fields = [int(v) for v in read("/proc/stat").splitlines()[0].split()[1:]]
        idle, total = fields[3] + fields[4], sum(fields)
        if self.last_cpu:
            d_idle, d_total = idle - self.last_cpu[0], total - self.last_cpu[1]
            if d_total > 0:
                self.cpu_percent = 100 * (1 - d_idle / d_total)
        self.last_cpu = (idle, total)
        return self.cpu_percent

    def sample_history(self, now):
        if now - self.last_sample < HISTORY_STEP and self.last_sample:
            return
        self.last_sample = now
        self.history["battery"].append(to_int(read(f"{BAT}/capacity")))
        # Average CPU use over the whole minute, not the last refresh.
        fields = [int(v) for v in read("/proc/stat").splitlines()[0].split()[1:]]
        idle, total = fields[3] + fields[4], sum(fields)
        if self.cpu_window and total > self.cpu_window[1]:
            busy = 100 * (1 - (idle - self.cpu_window[0]) / (total - self.cpu_window[1]))
            self.history["cpu"].append(busy)
        self.cpu_window = (idle, total)
        self.history["cpu_temp"].append(thermal("BIG") or 0)
        self.save_history()

    def network(self, now):
        ssid = run("nmcli", "-t", "-g", "GENERAL.CONNECTION", "dev", "show", WIFI_IF)
        ip = ""
        for line in run("ip", "-4", "-o", "addr", "show", WIFI_IF).splitlines():
            ip = line.split()[3].split("/")[0]
        quality = 0
        for line in read("/proc/net/wireless").splitlines():
            if line.strip().startswith(WIFI_IF + ":"):
                quality = int(float(line.split()[2]))
        rx = to_int(read(f"/sys/class/net/{WIFI_IF}/statistics/rx_bytes"))
        tx = to_int(read(f"/sys/class/net/{WIFI_IF}/statistics/tx_bytes"))
        rates = (0.0, 0.0)
        if self.last_net:
            t0, rx0, tx0 = self.last_net
            dt = max(now - t0, 0.1)
            rates = ((rx - rx0) / dt, (tx - tx0) / dt)
        self.last_net = (now, rx, tx)
        return {"ssid": ssid, "ip": ip, "signal": min(quality / 70, 1.0), "rx": rates[0], "tx": rates[1]}

    def battery(self):
        status = read(f"{BAT}/status")
        if read(f"{BAT}/batt_slate_mode") == "1":
            state, colour = TEXT["paused"], ACCENT
        elif status == "Charging":
            state, colour = TEXT["charging"], OK
        elif status == "Full":
            state, colour = TEXT["full"], OK
        else:
            state, colour = TEXT["discharging"], WARN
        return {
            "capacity": to_int(read(f"{BAT}/capacity")),
            "state": state,
            "colour": colour,
            "voltage": to_int(read(f"{BAT}/voltage_now")) / 1e6,
            "current": to_int(read(f"{BAT}/current_now")),
            "temp": to_int(read(f"{BAT}/temp")) / 10,
        }

    def system(self):
        mem = {}
        for line in read("/proc/meminfo").splitlines():
            key, value = line.split(":", 1)
            mem[key] = int(value.split()[0]) * 1024
        disks = []
        seen = set()
        for mount in ("/", "/home"):
            if not os.path.ismount(mount):
                continue
            dev = os.stat(mount).st_dev
            if dev in seen:
                continue
            seen.add(dev)
            usage = shutil.disk_usage(mount)
            disks.append((mount, usage.used, usage.total, usage.free))
        return {
            "cpu": self.cpu_usage(),
            "cpus": os.cpu_count() or 1,
            "cpu_temp": thermal("BIG"),
            "temps": [(TEXT[key], thermal(zone)) for key, zone in
                      (("t_big", "BIG"), ("t_little", "LITTLE"), ("t_gpu", "G3D"), ("t_battery", "battery"))],
            "mem_used": mem["MemTotal"] - mem["MemAvailable"],
            "mem_total": mem["MemTotal"],
            "disks": disks,
        }

    def services(self):
        return [(name, os.path.exists(f"/run/openrc/started/{name}")) for name in SERVICES]

    def collect(self, now):
        seconds = int(float(read("/proc/uptime", "0").split()[0]))
        days, rest = divmod(seconds, 86400)
        hours, minutes = rest // 3600, rest % 3600 // 60
        uptime = (f"{days} {TEXT['days']} " if days else "") + f"{hours} h {minutes:02d}"
        local = time.localtime()
        return {
            "time": time.strftime("%H:%M", local),
            "clock": time.strftime("%H:%M:%S", local),
            "date": f"{WEEKDAYS[local.tm_wday]} {local.tm_mday} {MONTHS[local.tm_mon - 1]}",
            "host": socket.gethostname(),
            "uptime": uptime,
            "battery": self.battery(),
            "network": self.network(now),
            "system": self.system(),
            "services": self.services(),
        }


class Processes:
    """htop-like data: per-core usage, memory and swap, top processes."""

    def __init__(self):
        self.last_cores = {}
        self.last_procs = {}
        self.last_time = None
        self.users = {}

    def user(self, uid):
        if uid not in self.users:
            try:
                self.users[uid] = pwd.getpwuid(uid).pw_name
            except KeyError:
                self.users[uid] = str(uid)
        return self.users[uid]

    def cores(self):
        result = []
        for line in read("/proc/stat").splitlines()[1:]:
            if not line.startswith("cpu"):
                break
            name, *fields = line.split()
            fields = [int(v) for v in fields]
            idle, total = fields[3] + fields[4], sum(fields)
            usage = 0.0
            if name in self.last_cores:
                d_idle, d_total = idle - self.last_cores[name][0], total - self.last_cores[name][1]
                usage = 100 * (1 - d_idle / d_total) if d_total > 0 else 0.0
            self.last_cores[name] = (idle, total)
            freq = to_int(read(f"/sys/devices/system/cpu/{name}/cpufreq/scaling_cur_freq")) // 1000
            result.append((int(name[3:]), max(0.0, usage), freq))
        return result

    def processes(self, now):
        dt = (now - self.last_time) if self.last_time else None
        self.last_time = now
        page = os.sysconf("SC_PAGE_SIZE")
        procs, current, running = [], {}, 0
        for entry in os.listdir("/proc"):
            if not entry.isdigit():
                continue
            pid = int(entry)
            stat = read(f"/proc/{pid}/stat")
            if not stat:
                continue
            comm = stat[stat.find("(") + 1:stat.rfind(")")]
            fields = stat[stat.rfind(")") + 2:].split()
            state = fields[0]
            ticks = int(fields[11]) + int(fields[12])
            rss = int(fields[21]) * page
            current[pid] = ticks
            running += state == "R"
            cpu = 0.0
            if dt and pid in self.last_procs:
                cpu = 100 * (ticks - self.last_procs[pid]) / (dt * CLK_TCK)
            uid = 0
            for line in read(f"/proc/{pid}/status").splitlines():
                if line.startswith("Uid:"):
                    uid = int(line.split()[1])
                    break
            cmd = read(f"/proc/{pid}/cmdline").replace("\0", " ").strip()
            procs.append({"pid": pid, "user": self.user(uid), "cpu": cpu, "rss": rss,
                          "state": state, "cmd": cmd or f"[{comm}]", "kernel": not cmd})
        self.last_procs = current
        procs.sort(key=lambda p: (p["cpu"], p["rss"]), reverse=True)
        return procs, running

    def collect(self, now):
        mem = {}
        for line in read("/proc/meminfo").splitlines():
            key, value = line.split(":", 1)
            mem[key] = int(value.split()[0]) * 1024
        procs, running = self.processes(now)
        return {
            "clock": time.strftime("%H:%M:%S"),
            "cores": self.cores(),
            "mem_used": mem["MemTotal"] - mem["MemAvailable"],
            "mem_total": mem["MemTotal"],
            "swap_used": mem.get("SwapTotal", 0) - mem.get("SwapFree", 0),
            "swap_total": mem.get("SwapTotal", 0),
            "procs": procs,
            "running": running,
        }


# ---------------------------------------------------------------- drawing

class Painter:
    def __init__(self, width, height):
        self.width, self.height = width, height
        f = lambda name, size: ImageFont.truetype(f"{FONT_DIR}/{name}", size)
        self.f_clock = f("DejaVuSans-Bold.ttf", 104)
        self.f_big = f("DejaVuSans-Bold.ttf", 60)
        self.f_title = f("DejaVuSans-Bold.ttf", 26)
        self.f_text = f("DejaVuSans.ttf", 26)
        self.f_value = f("DejaVuSans-Bold.ttf", 28)
        self.f_small = f("DejaVuSans.ttf", 21)
        self.f_mono = f("DejaVuSansMono.ttf", 21)
        self.f_mono_bold = f("DejaVuSansMono-Bold.ttf", 21)

    def bar(self, d, box, fraction, colour, band=None):
        x0, y0, x1, y1 = box
        r = (y1 - y0) // 2
        d.rounded_rectangle(box, r, fill=TRACK)
        if band:
            bx0 = x0 + (x1 - x0) * band[0]
            bx1 = x0 + (x1 - x0) * band[1]
            d.rectangle((bx0, y0, bx1, y1), fill=BAND)
        fraction = max(0.0, min(fraction, 1.0))
        if fraction > 0:
            d.rounded_rectangle((x0, y0, max(x0 + 2 * r, x0 + (x1 - x0) * fraction), y1), r, fill=colour)

    def chart(self, d, box, values, lo, hi, colour, band=None):
        x0, y0, x1, y1 = box
        if band:
            for level in band:
                y = y1 - (y1 - y0) * (level - lo) / (hi - lo)
                d.line((x0, y, x1, y), fill=BAND, width=2)
        values = list(values)
        if len(values) < 2:
            d.line((x0, y1, x1, y1), fill=TRACK, width=2)
            return
        step = (x1 - x0) / (HISTORY_LEN - 1)
        start = x1 - step * (len(values) - 1)
        points = [(start + i * step,
                   y1 - (y1 - y0) * (min(max(v, lo), hi) - lo) / (hi - lo)) for i, v in enumerate(values)]
        d.line(points, fill=colour, width=3, joint="curve")

    def card(self, d, y, height, title, badge=None, badge_colour=DIM):
        x0, x1 = W_MARGIN, self.width - W_MARGIN
        d.rounded_rectangle((x0, y, x1, y + height), RADIUS, fill=CARD)
        d.text((x0 + CARD_PAD, y + CARD_PAD), title.upper(), font=self.f_small, fill=DIM)
        if badge:
            d.text((x1 - CARD_PAD, y + CARD_PAD), badge, font=self.f_small, fill=badge_colour, anchor="ra")
        return x0 + CARD_PAD, x1 - CARD_PAD, y + CARD_PAD + 40

    def signal_icon(self, d, x, y, level, colour):
        for i in range(4):
            h = 8 + i * 7
            filled = level > i / 4 + 0.01
            d.rounded_rectangle((x + i * 12, y - h, x + i * 12 + 8, y), 2, fill=colour if filled else TRACK)

    def render(self, s, history):
        img = Image.new("RGB", (self.width, self.height), BG)
        d = ImageDraw.Draw(img)
        left, right = W_MARGIN + 8, self.width - W_MARGIN - 8

        # Header: clock, date, host.
        d.text((left, 36), s["time"], font=self.f_clock, fill=FG)
        d.text((right, 58), s["host"], font=self.f_value, fill=ACCENT, anchor="ra")
        d.text((right, 100), TEXT["up"].format(uptime=s["uptime"]), font=self.f_small, fill=DIM, anchor="ra")
        d.text((left + 4, 166), s["date"], font=self.f_value, fill=DIM)
        y = 226

        # Battery card.
        b = s["battery"]
        x0, x1, cy = self.card(d, y, 296, TEXT["battery"], b["state"], b["colour"])
        d.text((x0, cy), f"{b['capacity']} %", font=self.f_big, fill=FG)
        d.text((x1, cy + 4), TEXT["limit"].format(low=CHARGE_LOW, high=CHARGE_HIGH),
               font=self.f_text, fill=DIM, anchor="ra")
        d.text((x1, cy + 40), f"{b['voltage']:.2f} V · {b['current']:+d} mA · {b['temp']:.1f} °C".replace(".", ","),
               font=self.f_small, fill=DIM, anchor="ra")
        self.bar(d, (x0, cy + 92, x1, cy + 112), b["capacity"] / 100, b["colour"],
                 band=(CHARGE_LOW / 100, CHARGE_HIGH / 100))
        self.chart(d, (x0, cy + 128, x1, cy + 200), history["battery"], 0, 100, b["colour"],
                   band=(CHARGE_LOW, CHARGE_HIGH))
        d.text((x0, cy + 208), TEXT["history"], font=self.f_small, fill=DIM)
        y += 296 + GAP

        # Network card.
        n = s["network"]
        connected = bool(n["ssid"] and n["ip"])
        x0, x1, cy = self.card(d, y, 190, TEXT["network"])
        if connected:
            self.signal_icon(d, x1 - 44, cy - 14, n["signal"], OK)
            d.text((x0, cy), n["ssid"], font=self.f_value, fill=FG)
            d.text((x0, cy + 44), n["ip"], font=self.f_value, fill=ACCENT)
            d.text((x0, cy + 92), f"↓ {human_bytes(n['rx'])}/s    ↑ {human_bytes(n['tx'])}/s",
                   font=self.f_text, fill=DIM)
        else:
            d.text((x0, cy), TEXT["no_wifi"], font=self.f_value, fill=BAD)
        y += 190 + GAP

        # System card.
        sy = s["system"]
        rows = 2 + len(sy["disks"])
        height = 40 + CARD_PAD + rows * ROW + 92
        x0, x1, cy = self.card(d, y, height, TEXT["system"])
        cpu_colour = OK if sy["cpu"] < 70 else WARN if sy["cpu"] < 90 else BAD
        self.metric(d, x0, x1, cy, TEXT["cpu"].format(cpus=sy["cpus"]), f"{sy['cpu']:.0f} %",
                    sy["cpu"] / 100, cpu_colour)
        cy += ROW
        self.metric(d, x0, x1, cy, TEXT["memory"],
                    f"{human_bytes(sy['mem_used'])} / {human_bytes(sy['mem_total'])}",
                    sy["mem_used"] / sy["mem_total"], ACCENT)
        cy += ROW
        for mount, used, total, free in sy["disks"]:
            self.metric(d, x0, x1, cy, TEXT["disk"].format(mount=mount),
                        TEXT["free"].format(free=human_bytes(free)), used / total, ACCENT)
            cy += ROW
        self.chart(d, (x0, cy + 4, x1, cy + 58), history["cpu"], 0, 100, ACCENT)
        d.text((x0, cy + 64), f"{TEXT['cpu'].format(cpus=sy['cpus'])} · {TEXT['history']}",
               font=self.f_small, fill=DIM)
        y += height + GAP

        # Temperatures card: one chip per sensor.
        temps = [(label, t) for label, t in sy["temps"] if t is not None]
        if temps:
            x0, x1, cy = self.card(d, y, 40 + CARD_PAD + 84, TEXT["temps"])
            col = (x1 - x0) / len(temps)
            for i, (label, t) in enumerate(temps):
                cx = x0 + col * i
                colour = OK if t < 60 else WARN if t < 75 else BAD
                d.text((cx, cy), f"{t:.0f}°", font=self.f_value, fill=colour)
                d.text((cx, cy + 40), label, font=self.f_small, fill=DIM)
            y += 40 + CARD_PAD + 84 + GAP

        # Services card.
        services = s["services"]
        x0, x1, cy = self.card(d, y, 40 + CARD_PAD + 50, TEXT["services"])
        x = x0
        for name, up in services:
            colour = OK if up else BAD
            d.ellipse((x, cy + 6, x + 16, cy + 22), fill=colour)
            d.text((x + 26, cy), name, font=self.f_text, fill=FG if up else BAD)
            x += 26 + d.textlength(name, font=self.f_text) + 34
        y += 40 + CARD_PAD + 50 + GAP

        self.footer(d, TEXT["updated"].format(time=s["clock"]), page=0)
        return img

    def power_icon_box(self):
        cx, cy, r = self.width - W_MARGIN - 34, self.height - 60, 30
        return (cx - r, cy - r, cx + r, cy + r)

    def power_symbol(self, d, cx, cy, r, colour, width=4):
        d.arc((cx - r, cy - r, cx + r, cy + r), start=-60, end=240, fill=colour, width=width)
        d.line((cx, cy - r - 2, cx, cy), fill=colour, width=width)

    def footer(self, d, text, page):
        x0, y0, x1, y1 = self.power_icon_box()
        d.ellipse((x0, y0, x1, y1), fill=CARD)
        self.power_symbol(d, (x0 + x1) // 2, (y0 + y1) // 2, 13, DIM, width=3)
        d.text((self.width // 2, self.height - 92), text, font=self.f_small, fill=DIM, anchor="mm")
        for i in range(PAGES):
            cx = self.width // 2 + (i - (PAGES - 1) / 2) * 26
            colour = FG if i == page else TRACK
            d.ellipse((cx - 6, self.height - 66, cx + 6, self.height - 54), fill=colour)
        d.text((self.width // 2, self.height - 30), TEXT["hint"], font=self.f_small, fill=DIM, anchor="mm")

    def countdown(self, img, remaining):
        """Copy of img with the sleep timer: a thin bar at the top, and a
        banner during the dim phase."""
        img = img.copy()
        d = ImageDraw.Draw(img)
        fraction = max(0.0, min(remaining / SCREEN_TIMEOUT, 1.0))
        dimming = remaining <= DIM_BEFORE
        d.rectangle((0, 0, self.width, 5), fill=BG)
        d.rectangle((0, 0, int(self.width * fraction), 5), fill=WARN if dimming else TRACK)
        if dimming:
            text = TEXT["sleep_soon"].format(seconds=max(1, int(remaining + 0.99)))
            # Replaces the "updated at" line of the footer.
            box = (W_MARGIN, self.height - 112, self.width - W_MARGIN, self.height - 74)
            d.rounded_rectangle(box, 18, fill=(60, 46, 14))
            d.text((self.width // 2, (box[1] + box[3]) // 2), text, font=self.f_small, fill=WARN, anchor="mm")
        return img

    MENU_ITEMS = ("poweroff", "reboot", "cancel")

    def menu_boxes(self):
        """Screen boxes of the power menu buttons, in MENU_ITEMS order."""
        top = self.height // 2 - 150
        return [(W_MARGIN + 40, top + i * 140, self.width - W_MARGIN - 40, top + i * 140 + 112)
                for i in range(len(self.MENU_ITEMS))]

    def power_menu(self, background, selected):
        img = Image.blend(background, Image.new("RGB", background.size, BG), 0.88)
        d = ImageDraw.Draw(img)
        cx = self.width // 2
        self.power_symbol(d, cx, self.height // 2 - 330, 34, FG, width=6)
        d.text((cx, self.height // 2 - 250), TEXT["power_menu"], font=self.f_big, fill=FG, anchor="mm")
        colours = {"poweroff": BAD, "reboot": WARN, "cancel": DIM}
        for i, (item, box) in enumerate(zip(self.MENU_ITEMS, self.menu_boxes())):
            colour = colours[item]
            active = i == selected
            d.rounded_rectangle(box, 30, fill=colour if active else CARD, outline=colour, width=4)
            d.text(((box[0] + box[2]) // 2, (box[1] + box[3]) // 2), TEXT[item], font=self.f_big,
                   fill=BG if active else colour, anchor="mm")
        d.text((cx, self.menu_boxes()[-1][3] + 60), TEXT["power_menu_help"], font=self.f_small,
               fill=DIM, anchor="mm")
        return img

    def message(self, title, subtitle):
        img = Image.new("RGB", (self.width, self.height), BG)
        d = ImageDraw.Draw(img)
        self.power_symbol(d, self.width // 2, self.height // 2 - 120, 40, ACCENT, width=6)
        d.text((self.width // 2, self.height // 2), title, font=self.f_big, fill=FG, anchor="mm")
        d.text((self.width // 2, self.height // 2 + 70), subtitle, font=self.f_text, fill=DIM, anchor="mm")
        return img

    @staticmethod
    def usage_colour(pct):
        return OK if pct < 50 else WARN if pct < 85 else BAD

    def render_processes(self, p):
        img = Image.new("RGB", (self.width, self.height), BG)
        d = ImageDraw.Draw(img)
        left, right = W_MARGIN + 8, self.width - W_MARGIN - 8
        d.text((left, 40), TEXT["processes"], font=self.f_big, fill=FG)
        d.text((right, 52), p["clock"], font=self.f_value, fill=ACCENT, anchor="ra")
        d.text((right, 92), TEXT["tasks"].format(total=len(p["procs"]), running=p["running"]),
               font=self.f_small, fill=DIM, anchor="ra")
        y = 140

        # Per-core gauges, two columns.
        cores = p["cores"]
        rows = (len(cores) + 1) // 2
        height = 40 + CARD_PAD + rows * 44 + 4
        x0, x1, cy = self.card(d, y, height, TEXT["cores"])
        col_w = (x1 - x0 - 30) / 2
        for i, (num, pct, freq) in enumerate(cores):
            cx = x0 + (i // rows) * (col_w + 30)
            ry = cy + (i % rows) * 44
            d.text((cx, ry), f"{num}", font=self.f_mono_bold, fill=DIM)
            self.bar(d, (cx + 26, ry + 6, cx + col_w - 120, ry + 20), pct / 100, self.usage_colour(pct))
            label = f"{pct:3.0f}% {freq / 1000:.1f}G" if freq else f"{pct:3.0f}%"
            d.text((cx + col_w, ry), label.replace(".", ","), font=self.f_mono, fill=FG, anchor="ra")
        y += height + GAP

        # Memory and swap.
        x0, x1, cy = self.card(d, y, 40 + CARD_PAD + 2 * ROW - 6, TEXT["memory_swap"])
        self.metric(d, x0, x1, cy, TEXT["memory"],
                    f"{human_bytes(p['mem_used'])} / {human_bytes(p['mem_total'])}",
                    p["mem_used"] / p["mem_total"], ACCENT)
        swap_frac = p["swap_used"] / p["swap_total"] if p["swap_total"] else 0
        swap_text = (f"{human_bytes(p['swap_used'])} / {human_bytes(p['swap_total'])}"
                     if p["swap_total"] else TEXT["swap_off"])
        self.metric(d, x0, x1, cy + ROW, TEXT["swap"], swap_text, swap_frac, WARN)
        y += 40 + CARD_PAD + 2 * ROW - 6 + GAP

        # Process table.
        bottom = self.height - 120
        x0, x1, cy = self.card(d, y, bottom - y, TEXT["processes"])
        cols = [(x0, TEXT["col_pid"], "la"), (x0 + 84, TEXT["col_user"], "la"),
                (x0 + 250, TEXT["col_cpu"], "ra"), (x0 + 350, TEXT["col_mem"], "ra"),
                (x0 + 372, TEXT["col_cmd"], "la")]
        for x, title, anchor in cols:
            d.text((x, cy), title, font=self.f_mono_bold, fill=DIM, anchor=anchor)
        row_h = 34
        ry = cy + 38
        for i, proc in enumerate(p["procs"]):
            if ry + row_h > bottom - CARD_PAD:
                break
            if i % 2 == 0:
                d.rounded_rectangle((x0 - 10, ry - 4, x1 + 10, ry + row_h - 6), 8, fill=(28, 35, 50))
            fg = DIM if proc["kernel"] else FG
            d.text((x0, ry), str(proc["pid"]), font=self.f_mono, fill=DIM)
            d.text((x0 + 84, ry), proc["user"][:8], font=self.f_mono, fill=ACCENT if proc["user"] != "root" else DIM)
            d.text((x0 + 250, ry), f"{proc['cpu']:.1f}".replace(".", ","), font=self.f_mono_bold,
                   fill=self.usage_colour(proc["cpu"]) if proc["cpu"] >= 1 else DIM, anchor="ra")
            d.text((x0 + 350, ry), human_bytes(proc["rss"]).replace(" ", ""), font=self.f_mono, fill=fg, anchor="ra")
            cmd = proc["cmd"]
            max_w = x1 - (x0 + 372)
            while cmd and d.textlength(cmd, font=self.f_mono) > max_w:
                cmd = cmd[:-2]
            if cmd != proc["cmd"]:
                cmd = cmd[:-1] + "…"
            d.text((x0 + 372, ry), cmd, font=self.f_mono, fill=fg)
            ry += row_h

        self.footer(d, "", page=1)
        return img

    def metric(self, d, x0, x1, y, label, value, fraction, colour):
        d.text((x0, y), label, font=self.f_text, fill=DIM)
        d.text((x1, y), value, font=self.f_value, fill=FG, anchor="ra")
        self.bar(d, (x0, y + 40, x1, y + 50), fraction, colour)


# ---------------------------------------------------------------- display

class Screen:
    def __init__(self):
        self.fb = open("/dev/fb0", "r+b", buffering=0)
        self.vinfo = bytearray(160)
        fcntl.ioctl(self.fb, FBIOGET_VSCREENINFO, self.vinfo)
        self.width, self.height = struct.unpack_from("2I", self.vinfo, 0)
        self.mem = mmap.mmap(self.fb.fileno(), self.width * self.height * 4)
        self.on = True  # unknown at start: force the first power(False)
        self.dimmed = False

    def power(self, on):
        if on == self.on:
            return
        if on:
            write(f"{FB_SYS}/blank", "0")
            write(BACKLIGHT, BRIGHTNESS)
        else:
            write(BACKLIGHT, "0")
            write(f"{FB_SYS}/blank", "1")
        self.on = on
        self.dimmed = False

    def dim(self, dimmed):
        if self.on and dimmed != self.dimmed:
            write(BACKLIGHT, DIM_BRIGHTNESS if dimmed else BRIGHTNESS)
            self.dimmed = dimmed

    def slide(self, old, new, direction, steps=4):
        """Short horizontal slide from old to new (direction -1: to the left)."""
        for i in range(1, steps):
            offset = int(self.width * i / steps)
            frame = Image.new("RGB", (self.width, self.height))
            if direction < 0:
                frame.paste(old, (-offset, 0))
                frame.paste(new, (self.width - offset, 0))
            else:
                frame.paste(old, (offset, 0))
                frame.paste(new, (offset - self.width, 0))
            self.show(frame)
        self.show(new)

    def show(self, img):
        # Framebuffer pixel order is R, G, B, A, like Pillow's RGBA.
        self.mem[:] = img.convert("RGBA").tobytes()
        try:
            fcntl.ioctl(self.fb, FBIOPAN_DISPLAY, self.vinfo)
        except OSError:
            pass


def read_events(fd):
    try:
        data = os.read(fd, EVENT_SIZE * 64)
    except OSError:
        return []
    return [struct.unpack_from(EVENT_FORMAT, data, i)
            for i in range(0, len(data) - EVENT_SIZE + 1, EVENT_SIZE)]


def main():
    write(PIDFILE, str(os.getpid()))
    screen = Screen()
    painter = Painter(screen.width, screen.height)
    monitor = Monitor()
    processes = Processes()
    screen.power(False)

    # SIGUSR1 -> screenshot. The wakeup pipe makes select() return at once.
    wake_r, wake_w = os.pipe()
    os.set_blocking(wake_w, False)
    signal.set_wakeup_fd(wake_w)
    screenshot_requested = [False]
    signal.signal(signal.SIGUSR1, lambda *_: screenshot_requested.__setitem__(0, True))

    inputs, touches = [], {}
    for path, name in find_inputs():
        fd = os.open(path, os.O_RDONLY | os.O_NONBLOCK)
        inputs.append(fd)
        if name == "sec_touchscreen":
            touches[fd] = Touch(fd, screen.width, screen.height)

    def render(page, now):
        if page == 0:
            return painter.render(monitor.collect(now), monitor.history)
        return painter.render_processes(processes.collect(now))

    def inside(box, x, y):
        return box[0] <= x <= box[2] and box[1] <= y <= box[3]

    def run_power_action(action):
        """Show a farewell screen, then hand over to OpenRC."""
        title, subtitle = ((TEXT["poweroff_now"], TEXT["poweroff_wait"]) if action == "poweroff"
                           else (TEXT["reboot_now"], TEXT["reboot_wait"]))
        screen.dim(False)
        screen.show(painter.message(title, subtitle))
        subprocess.Popen([action])

    page = 0
    frame = None
    deadline = 0.0
    last_render = 0.0
    power_down_at = None  # time the power button went down, while held
    long_fired = False
    woke_by_press = False
    menu = None  # selected item index while the power menu is open
    menu_since = 0.0
    shutting_down = False
    while True:
        now = time.monotonic()
        monitor.sample_history(now)
        if screen.on:
            remaining = deadline - now
            # Wake up for the dim threshold, the deadline, and every second
            # during the countdown.
            step = 1.0 if remaining <= DIM_BEFORE else min(REFRESH, remaining - DIM_BEFORE)
            timeout = max(0.05, min(step, remaining))
        else:
            timeout = max(1.0, HISTORY_STEP - (now - monitor.last_sample))
        if power_down_at is not None and not long_fired:
            timeout = max(0.05, min(timeout, LONG_PRESS - (now - power_down_at)))
        ready, _, _ = select.select(inputs + [wake_r], [], [], timeout)
        now = time.monotonic()
        activity = short_power = False
        turn = 0
        tap = None
        menu_move = 0
        for fd in ready:
            if fd == wake_r:
                os.read(wake_r, 64)
                continue
            for _, _, ev_type, code, value in read_events(fd):
                if fd in touches:
                    gesture = touches[fd].feed(ev_type, code, value)
                    if gesture and gesture[0] == "swipe":
                        turn = turn or gesture[1]
                    elif gesture and gesture[0] == "tap":
                        tap = gesture[1:]
                if ev_type == EV_ABS:
                    activity = True
                if ev_type != EV_KEY or value == 2:  # ignore autorepeat
                    continue
                if code == KEY_POWER:
                    if value == 1:
                        activity = True
                        power_down_at, long_fired = now, False
                        woke_by_press = not screen.on
                    elif power_down_at is not None:
                        short_power = not long_fired
                        power_down_at = None
                elif value == 1:
                    activity = True
                    if code in (KEY_VOLUMEUP, KEY_VOLUMEDOWN):
                        step_dir = 1 if code == KEY_VOLUMEDOWN else -1
                        if menu is not None:
                            menu_move = step_dir
                        elif screen.on:
                            turn = turn or step_dir

        if screenshot_requested[0]:
            screenshot_requested[0] = False
            os.makedirs(os.path.dirname(SCREENSHOT), exist_ok=True)
            if processes.last_time is None or now - processes.last_time > 10:
                processes.collect(now)  # CPU figures need two samples
                time.sleep(1)
                now = time.monotonic()
            shots = [(render(0, now), SCREENSHOT), (render(1, now), SCREENSHOT.replace(".png", "-2.png"))]
            # Also show the dim-phase overlay and the power menu.
            shots.append((painter.countdown(shots[0][0], 7), SCREENSHOT.replace(".png", "-dim.png")))
            shots.append((painter.power_menu(shots[0][0], 0), SCREENSHOT.replace(".png", "-menu.png")))
            for img, path in shots:
                img.save(path + ".tmp", "PNG")
                os.replace(path + ".tmp", path)

        if shutting_down:
            continue

        # Long press: open the power menu (and light the panel if needed).
        if power_down_at is not None and not long_fired and now - power_down_at >= LONG_PRESS:
            long_fired = True
            screen.power(True)
            # Start on "cancel" so that a stray short press can't power off.
            menu, menu_since = len(Painter.MENU_ITEMS) - 1, now
            deadline = now + SCREEN_TIMEOUT
        if activity:
            deadline = now + SCREEN_TIMEOUT  # any touch or key restarts the timer
            if menu is not None:
                menu_since = now
            if not screen.on:
                screen.power(True)
                turn, tap = 0, None  # the wake-up gesture must not act as well

        # Power menu interaction.
        if menu is not None:
            action = None
            if menu_move:
                menu = (menu + menu_move) % len(Painter.MENU_ITEMS)
            if short_power:
                action = Painter.MENU_ITEMS[menu]
            if tap:
                hit = [i for i, box in enumerate(painter.menu_boxes()) if inside(box, *tap)]
                action = Painter.MENU_ITEMS[hit[0]] if hit else "cancel"
            if now - menu_since >= MENU_TIMEOUT:
                action = "cancel"
            if action in ("poweroff", "reboot"):
                shutting_down = True
                run_power_action(action)
                continue
            if action == "cancel":
                menu = None
            elif screen.on and frame is not None:
                screen.dim(False)
                screen.show(painter.power_menu(frame, menu))
                continue
        elif short_power and screen.on and not woke_by_press:
            screen.power(False)
            page, frame = 0, None
            continue
        elif tap and screen.on and inside(painter.power_icon_box(), *tap):
            menu, menu_since = len(Painter.MENU_ITEMS) - 1, now
            if frame is not None:
                screen.dim(False)
                screen.show(painter.power_menu(frame, menu))
            continue

        if screen.on and now >= deadline:
            screen.power(False)
            page, frame, menu = 0, None, None
            continue
        if not screen.on:
            continue
        remaining = deadline - now
        screen.dim(remaining <= DIM_BEFORE)
        if turn and frame is not None:
            new_page = (page + (1 if turn < 0 else -1)) % PAGES
            new_frame = render(new_page, now)
            screen.slide(frame, new_frame, turn)
            page, frame = new_page, new_frame
            screen.show(painter.countdown(frame, remaining))
            continue
        # Redraw the data every REFRESH seconds; in between (countdown ticks)
        # only the overlay changes.
        if frame is None or now - last_render >= REFRESH - 0.05:
            frame = render(page, now)
            last_render = now
        if menu is not None:
            screen.show(painter.power_menu(frame, menu))
        else:
            screen.show(painter.countdown(frame, remaining))

if __name__ == "__main__":
    main()
