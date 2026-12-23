"""Measure 1260×786 windows on an empty 1440×900 Xvfb display.

Pass one binary, or a pre-preview baseline and the new build, in that order.
Alternate the order between rounds to reduce warm-cache bias.
"""
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from PIL import ImageGrab


def mouse(x, y):
    subprocess.run(["xdotool", "mousemove", str(x), str(y)], check=True)


def ticks(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().split()
    return int(fields[13]) + int(fields[14])


def cpu(pid, seconds):
    start = time.monotonic()
    first = ticks(pid)
    time.sleep(seconds)
    return 100 * (ticks(pid) - first) / os.sysconf("SC_CLK_TCK") / (time.monotonic() - start)


def canvas_sample():
    # Inside the first preview, clear of the empty-state text and toolbar.
    return ImageGrab.grab((348, 233, 587, 319), xdisplay=os.environ["DISPLAY"]).tobytes()


def run(binary, measure, expect_preview=None):
    mouse(720, 540)
    with tempfile.TemporaryDirectory(dir="target") as directory:
        base = str(Path(directory).resolve())
        env = dict(os.environ, HOME=base, XDG_CONFIG_HOME=base, XDG_DATA_HOME=base)
        # X11 can retain the previous last frame briefly after process exit.
        deadline = time.monotonic() + 4
        while ImageGrab.grab((106, 66, 294, 108), xdisplay=env["DISPLAY"]).getcolors(8) is None:
            if time.monotonic() >= deadline:
                raise RuntimeError("The display was not empty before launch")
            time.sleep(0.05)
        start = time.monotonic()
        proc = subprocess.Popen([binary], env=env)
        try:
            # An empty X surface is a single colour. Detect painted content in the app header.
            while True:
                logo = ImageGrab.grab((106, 66, 294, 108), xdisplay=env["DISPLAY"])
                elapsed = time.monotonic() - start
                if logo.getcolors(8) is None:
                    break
                if elapsed > 10 or proc.poll() is not None:
                    raise RuntimeError("Expected a blank dedicated display and a visible window")
                time.sleep(0.01)
            ms = round(1000 * elapsed)
            if not measure:
                return [ms]
            window = subprocess.check_output(["xdotool", "search", "--onlyvisible", "--pid", str(proc.pid)]).splitlines()[0]
            if expect_preview is not False:
                title = subprocess.check_output(["xdotool", "getwindowname", window], text=True).strip()
                assert title in {"DanQing", "丹青"}
            subprocess.run(["xdotool", "windowfocus", window], check=True)
            time.sleep(2)
            idle = cpu(proc.pid, 3)
            rss = int(Path(f"/proc/{proc.pid}/statm").read_text().split()[1])
            blank = canvas_sample()
            mouse(339, 146)  # 变清晰
            active = cpu(proc.pid, 1.8)
            time.sleep(0.5)
            shown = canvas_sample()
            if expect_preview is not None and (blank != shown) != expect_preview:
                raise RuntimeError("Unexpected preview visibility on hover")
            held = cpu(proc.pid, 2)
            if canvas_sample() != shown:
                raise RuntimeError("Last frame did not settle")
            mouse(720, 540)
            time.sleep(0.5)
            if canvas_sample() != blank:
                raise RuntimeError("Preview still visible after leaving the tool")
            hidden = cpu(proc.pid, 2)
            return [ms, rss * os.sysconf("SC_PAGE_SIZE") / 2**20, idle, active, held, hidden]
        finally:
            proc.terminate()
            proc.wait()
            time.sleep(0.35)


if __name__ == "__main__":
    if subprocess.check_output(["xdotool", "getdisplaygeometry"]).split() != [b"1440", b"900"]:
        raise RuntimeError("Use a dedicated 1440×900 Xvfb display")
    binaries = sys.argv[1:] or ["target/debug/danqing"]
    if len(binaries) > 2 or len(set(binaries)) != len(binaries):
        raise SystemExit("Usage: measure_x11.py [baseline] [binary]")
    rows = {binary: [] for binary in binaries}
    for binary in binaries:
        run(binary, False)
    print("first-frame ms, RSS MiB, CPU % (idle, hover 1.8s, held, hidden)")
    for i in range(5):
        order = reversed(binaries) if i % 2 else binaries
        for binary in order:
            expected = binary == binaries[-1] if len(binaries) == 2 else None
            sample = run(binary, True, expected)
            rows[binary].append(sample)
            print(binary, [round(v, 2) for v in sample], flush=True)
    for binary, samples in rows.items():
        print(binary, "median", [round(statistics.median(column), 2) for column in zip(*samples)])
