"""Render the approved icon at each native size with GdkPixbuf and Pillow."""

from pathlib import Path

import gi
from PIL import Image

gi.require_version("GdkPixbuf", "2.0")
from gi.repository import GdkPixbuf

ASSETS = Path(__file__).resolve().parents[1] / "assets" / "logo"
SIZES = (16, 24, 32, 48, 64, 128, 256)


def render(size):
    pixbuf = GdkPixbuf.Pixbuf.new_from_file_at_scale(
        str(ASSETS / "danqing-final.svg"), size, size, True
    )
    return Image.frombytes(
        "RGBA", (size, size), pixbuf.get_pixels(), "raw", "RGBA", pixbuf.get_rowstride()
    )


if __name__ == "__main__":
    frames = [render(size) for size in SIZES]
    for frame in frames:
        if frame.width in (64, 128):
            frame.save(ASSETS / f"danqing-final-{frame.width}.png")
    frames[-1].save(
        ASSETS / "danqing-final.ico",
        sizes=[frame.size for frame in frames],
        append_images=frames[:-1],
    )
