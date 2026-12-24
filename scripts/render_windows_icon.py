"""Render the Windows icon: the approved logo on a dark rounded tile.

The logo itself is cream (#F5EDD9) and disappears on a light Windows taskbar.
The tile keeps the same artwork readable on light and dark taskbars. The
in-app logo (danqing-final-64.png) and the Linux/macOS icons stay unchanged.
"""

from pathlib import Path

import gi
from PIL import Image

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf

ASSETS = Path(__file__).resolve().parents[1] / "assets" / "logo"
SIZES = (16, 24, 32, 48, 64, 128, 256)


def render(size):
    pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(
        str(ASSETS / "danqing-windows.svg"), size, size, True
    )
    return Image.frombytes(
        "RGBA", (size, size), pixbuf.get_pixels(), "raw", "RGBA", pixbuf.get_rowstride()
    )


if __name__ == "__main__":
    frames = [render(size) for size in SIZES]
    frames[-1].save(
        ASSETS / "danqing-final.ico",
        sizes=[frame.size for frame in frames],
        append_images=frames[:-1],
    )
