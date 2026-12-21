"""Blurs rectangles of a screen recording, each for a stretch of time, with ffmpeg: for
the demo video, whose part with the owner's Workspace account shows real calendars and
colleagues' names. Nothing leaves the computer.

usage:
    blur.py frame <video> <seconds> <picture.png>
        Saves the frame at that time, to measure the rectangles on (in the video's
        own pixels, which on a scaled screen are not the screen's).
    blur.py blur <video> <regions.json> <output video>
        Writes a copy with every region blurred while it is listed.

regions.json is a list of rectangles, each with its time in seconds:
    [{"x": 0, "y": 120, "w": 300, "h": 500, "from": 61.5, "to": 95}, ...]

A rectangle is widened to even pixels (the colours of a recording are stored for pairs of
pixels) and cut to the picture; one outside the picture is refused, as is one too small to
blur.

Check the result frame by frame where a region starts and ends: a window that moves,
or a list that scrolls, needs a region of its own for each position.
"""
import json
import math
import subprocess
import sys

# Strong enough that no letter of a 14 px name can be read.
STRENGTH = 20


def regions_from(data, width, height):
    """Checks the regions against a picture of width × height and gives them back as
    tuples (x, y, w, h, from, to), widened outwards to even pixels and cut to the
    picture."""
    found = []
    for i, r in enumerate(data):
        try:
            x, y, w, h = (int(r[k]) for k in ("x", "y", "w", "h"))
            start, end = float(r["from"]), float(r["to"])
        except (KeyError, TypeError, ValueError) as e:
            raise ValueError(f"region {i}: needs whole numbers x, y, w, h and times from, to ({e})")
        if not (math.isfinite(start) and math.isfinite(end)) or start < 0 or end <= start:
            raise ValueError(f"region {i}: needs an end after its start, both finite and not negative")
        if x < 0 or y < 0 or w < 1 or h < 1 or x >= width or y >= height:
            raise ValueError(f"region {i}: the rectangle must lie in the {width}×{height} picture")
        # ffmpeg crops a 4:2:0 picture at even pixels only and would silently drop an odd
        # first row or column: widen instead, never narrow.
        left, top = x - x % 2, y - y % 2
        right, bottom = min(width, x + w + (x + w) % 2), min(height, y + h + (y + h) % 2)
        if min(right - left, bottom - top) < 4:
            raise ValueError(f"region {i}: too small to blur, make it at least 4×4 pixels")
        found.append((left, top, right - left, bottom - top, start, end))
    if not found:
        raise ValueError("no regions")
    return found


def radii(w, h, strength=STRENGTH):
    """boxblur's radii for a rectangle: below half its shorter side for the brightness,
    below half of that for the colours, which a 4:2:0 picture has at half size."""
    side = min(w, h) // 2
    return max(1, min(strength, side - 1)), max(0, min(strength, side // 2 - 1))


def size(video):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                          "stream=width,height", "-of", "csv=p=0", video],
                         capture_output=True, text=True, check=True).stdout
    width, height = out.strip().split(",")
    return int(width), int(height)


def filter_graph(regions, strength=STRENGTH):
    """The ffmpeg filter graph that blurs each region while it is listed: the picture is
    split, each copy cut to its rectangle and blurred, and laid back over the picture at
    the same place during its time only."""
    n = len(regions)
    parts = [f"[0:v]split={n + 1}[v0]" + "".join(f"[c{i}]" for i in range(n))]
    # The blur runs only in its time: a recording with dozens of regions otherwise blurs every one of
    # them on every frame (35 minutes for a 7-minute video with 66 regions).
    for i, (x, y, w, h, start, end) in enumerate(regions):
        luma, chroma = radii(w, h, strength)
        parts.append(f"[c{i}]crop={w}:{h}:{x}:{y},"
                     f"boxblur={luma}:2:{chroma}:2:enable='between(t,{start},{end})'[b{i}]")
    for i, (x, y, _, _, start, end) in enumerate(regions):
        out = "out" if i == n - 1 else f"v{i + 1}"
        parts.append(f"[v{i}][b{i}]overlay={x}:{y}:enable='between(t,{start},{end})'[{out}]")
    return ";".join(parts)


def blur(video, regions_file, output):
    with open(regions_file) as f:
        regions = regions_from(json.load(f), *size(video))
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", video,
                    "-filter_complex", filter_graph(regions), "-map", "[out]", "-map", "0:a?",
                    # Every frame at its own time: a screen recording has a variable rate,
                    # which ffmpeg would otherwise make fixed, dropping frames, and the
                    # encoder's own time base would move frames by up to 40 ms.
                    "-fps_mode", "passthrough", "-enc_time_base", "filter",
                    "-c:a", "copy", output], check=True)


def frame(video, seconds, picture):
    """Saves the frame on screen at that time: the last one that starts at or before it.
    (ffmpeg's -ss gives the first one after it, which in a recording that writes a
    frame only on a change can be seconds later.) The whole video up to that time is
    read, so this takes some seconds."""
    seconds = float(seconds)
    if not math.isfinite(seconds) or seconds < 0:
        raise ValueError("the time must be a number of seconds, not negative")
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", video,
                    "-vf", f"select='lte(t,{seconds})'", "-fps_mode", "passthrough",
                    "-update", "1", picture], check=True)


if __name__ == "__main__":
    commands = {"frame": frame, "blur": blur}
    if len(sys.argv) == 5 and sys.argv[1] in commands:
        try:
            commands[sys.argv[1]](*sys.argv[2:])
        except ValueError as e:
            sys.exit(f"blur: {e}")
    else:
        sys.exit(__doc__)
