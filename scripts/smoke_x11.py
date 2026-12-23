"""Exercise Scheme A on a dedicated 1440×900 Xvfb display, without a real provider."""
import base64
import io
import json
import os
import subprocess
import tempfile
import threading
import time
import uuid
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

from PIL import Image, ImageGrab, ImageOps


def xdo(*args):
    return subprocess.check_output(["xdotool", *map(str, args)], text=True).strip()


def click(x, y):
    xdo("mousemove", x, y, "sleep", "0.1", "click", "1")
    time.sleep(0.20)


def wait_for(check):
    until = time.monotonic() + 15
    while time.monotonic() < until:
        if result := check():
            return result
        time.sleep(0.1)
    raise AssertionError("Timed out waiting for the expected UI or session state")


def check_logo(win):
    # Check the rendered pixels too. An SVG mask can silently lose the red band.
    def two_colors_visible():
        screen = ImageGrab.grab(xdisplay=os.environ["DISPLAY"])
        colors = {rgb for _, rgb in screen.crop((19, 14, 51, 46)).getcolors(1024)}
        return {(245, 237, 217), (188, 71, 57)} <= colors

    wait_for(two_colors_visible)
    icon = subprocess.check_output(
        ["xprop", "-id", win, "-len", "16", "-f", "_NET_WM_ICON", "32c", "_NET_WM_ICON"],
        text=True,
    )
    assert icon.partition("=")[2].strip().split(", ")[:2] == ["128", "128"]
    print("Two-color logo and 128×128 X11 window icon OK", flush=True)


def check_focus():
    # A focus change can arrive after the current frame was built. Another
    # input event must not be necessary to see the matching tool preview.
    def screen():
        return ImageGrab.grab(xdisplay=os.environ["DISPLAY"])

    def color_count(box, color):
        colors = screen().crop(box).getcolors(4096)
        return sum(n for n, rgb in colors if rgb == color)

    def card_visible():
        return color_count((260, 120, 261, 128), (75, 136, 173)) > 0

    def caption():
        return screen().crop((239, 284, 318, 315)).tobytes()

    for _ in range(10):
        xdo("key", "Tab")
        time.sleep(0.18)
        if color_count((217, 63, 288, 116), (140, 202, 246)) > 60:
            break
    else:
        raise AssertionError("Tab did not reach the first tool")
    wait_for(card_visible)
    first = caption()
    xdo("key", "Tab")
    wait_for(lambda: card_visible() and caption() != first)
    xdo("key", "Escape")
    wait_for(lambda: not card_visible())
    print("Tab shows and updates preview, Escape closes it", flush=True)

    chat = (1100, 0, 1440, 900)
    before = screen()
    xdo("mousemove", 1062, 90)
    wait_for(lambda: color_count((815, 120, 816, 128), (75, 136, 173)) > 0)
    assert screen().crop(chat).tobytes() == before.crop(chat).tobytes()
    xdo("mousemove", 730, 560)
    wait_for(lambda: color_count((815, 120, 816, 128), (75, 136, 173)) == 0)
    print("Rightmost preview leaves Chat intact and closes on pointer exit", flush=True)


def fixture(name):
    data = io.BytesIO()
    with Image.open(f"assets/demos/{name}.png") as image:
        frame = ImageOps.fit(image.convert("RGB"), (576, 384), Image.Resampling.LANCZOS)
        frame.save(data, "PNG")
    return base64.b64encode(data.getvalue()).decode("ascii")


class Mock(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_POST(self):
        body = self.rfile.read(int(self.headers["Content-Length"]))
        self.server.calls.append((self.path, b'name="image"' in body, b"\x89PNG" in body))
        index = len(self.server.calls) - 1
        if index >= len(self.server.images):
            self.send_error(400)
            return
        response = json.dumps({"data": [{"b64_json": self.server.images[index]}]}).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(response)))
        self.end_headers()
        self.wfile.write(response)


def exercise(root, server):
    data = root / "data" / "shadewisp"
    config = root / "config" / "shadewisp"
    config.mkdir(parents=True)
    provider = {
        "id": str(uuid.uuid4()), "name": "本机模拟", "kind": "OpenAI",
        "base_url": f"http://127.0.0.1:{server.server_port}/v1", "model": "gpt-image-1",
        # The client requires nonempty input. The mock ignores this public port number.
        "api_key": str(server.server_port),
    }
    (config / "providers.json").write_text(json.dumps({"items": [provider], "default": provider["id"]}))
    env = dict(os.environ, LC_ALL="zh_CN.UTF-8", HOME=str(root), XDG_CONFIG_HOME=str(config.parent),
               XDG_DATA_HOME=str(data.parent), NO_PROXY="127.0.0.1")
    xdo("mousemove", 730, 560)
    proc = subprocess.Popen(["target/debug/danqing"], env=env)

    def session():
        assert proc.poll() is None
        path = data / "workspace.json"
        if not path.exists():
            return {}
        work = json.loads(path.read_text())
        return work["sessions"][work["active"]]

    def done(n):
        s = session()
        history = s.get("history", [])
        if len(history) < n or history[-1]["status"] == "Running":
            return None
        assert len(history) == n and history[-1]["status"] == "Done"
        return s

    def capture(name):
        xdo("mousemove", 50, 380)
        time.sleep(0.45)
        ImageGrab.grab(xdisplay=env["DISPLAY"]).save(root.parent / f"smoke-{name}.png")

    try:
        win = subprocess.check_output(
            [
                "xdotool", "search", "--onlyvisible", "--sync", "--all",
                "--pid", str(proc.pid),
            ],
            timeout=10,
            text=True,
        ).splitlines()[0]
        # Match the UTF-8 title explicitly. X11 WM_NAME may be Latin-1.
        assert xdo("getwindowname", win) == "丹青"
        xdo("windowfocus", win, "windowmove", win, 0, 0, "windowsize", win, 1440, 900)
        time.sleep(0.7)
        check_logo(win)
        check_focus()
        click(1219, 777)
        xdo("type", "--delay", 35, "lighthouse at sunset")
        click(1391, 874)
        first = wait_for(lambda: done(1))["history"][0]
        assert first["mode"] == "text-to-image" and not first["refs"]
        print("Text to image OK", flush=True)

        click(1228, 782)
        xdo("type", "--delay", 40, "cool evening light")
        xdo("key", "ctrl+Return")
        second = wait_for(lambda: done(2))
        entry = second["history"][-1]
        assert entry["mode"] == "image-to-image" and entry["refs"] == first["results"]
        original = second["layers"][-1]
        assert original["asset"] == entry["results"][0]
        print("Auto image to image OK", flush=True)
        capture("chat")

        click(252, 91)
        click(1042, 141)
        third = wait_for(lambda: done(3))
        modified = third["layers"][-1]
        assert third["history"][-1]["action"] == "变清晰"
        assert len(third["layers"]) == len(second["layers"])
        assert original["id"] == modified["id"] and modified["asset"] != original["asset"]
        assert modified["undo"][-1]["asset"] == original["asset"]
        click(336, 140)
        wait_for(lambda: session()["layers"][-1]["asset"] == original["asset"])
        assert session()["layers"][-1]["redo"][-1]["asset"] == modified["asset"]
        assert server.calls == [
            ("/v1/images/generations", False, False),
            ("/v1/images/edits", True, True),
            ("/v1/images/edits", True, True),
        ]
        print("Edit in place and undo OK, generations + edits + edits", flush=True)

        before = len(server.calls)
        click(591, 91)  # collage
        click(299, 178)  # dark collage background
        click(940, 141)  # library
        click(390, 467)  # first chat result, third in reverse order
        assert len(session()["layers"]) == 2 and session()["layout"]
        click(1042, 141)
        result = wait_for(lambda: done(4))["history"][-1]
        capture("collage")
        assert result["action"] == "拼图 · 本地合成" and len(set(result["refs"])) == 2
        assert len(server.calls) == before
        asset = result["results"][0] + ".png"
        with Image.open(data / "images" / asset) as image:
            assert image.size == (2048, 1536)
            image.load()
            assert image.getpixel((0, 0))[:3] == (20, 20, 25)
        with Image.open(data / "thumbnails" / asset) as thumb:
            assert max(thumb.size) == 384
        print("Local two-image collage 2048×1536 OK, thumbnail OK, HTTP delta = 0")
    finally:
        proc.terminate()
        proc.wait(timeout=10)


if __name__ == "__main__":
    assert xdo("getdisplaygeometry") == "1440 900"
    with tempfile.TemporaryDirectory(dir="target") as temp, HTTPServer(("127.0.0.1", 0), Mock) as mock:
        mock.images = list(map(fixture, ("sun", "moon", "night")))
        mock.calls = []
        threading.Thread(target=mock.serve_forever, daemon=True).start()
        try:
            exercise(Path(temp).resolve(), mock)
        finally:
            mock.shutdown()
