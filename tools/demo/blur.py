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

Check the result frame by frame where a region starts and ends: a window that moves,
or a list that scrolls, needs a region of its own for each position.
"""
import json
import subprocess
import sys

# Strong enough that no letter of a 14 px name can be read.
STRENGTH = 20


def regions_from(data):
    """Checks the regions and gives them back as tuples (x, y, w, h, from, to)."""
    found = []
    for i, r in enumerate(data):
        try:
            x, y, w, h = (int(r[k]) for k in ("x", "y", "w", "h"))
            start, end = float(r["from"]), float(r["to"])
        except (KeyError, TypeError, ValueError) as e:
            raise ValueError(f"region {i}: needs whole numbers x, y, w, h and times from, to ({e})")
        if x < 0 or y < 0 or w < 1 or h < 1 or end <= start:
            raise ValueError(f"region {i}: a rectangle inside the picture and an end after its start")
        found.append((x, y, w, h, start, end))
    if not found:
        raise ValueError("no regions")
    return found


def filter_graph(regions, strength=STRENGTH):
    """The ffmpeg filter graph that blurs each region while it is listed: the picture is
    split, each copy cut to its rectangle and blurred, and laid back over the picture at
    the same place during its time only."""
    n = len(regions)
    parts = [f"[0:v]split={n + 1}[v0]" + "".join(f"[c{i}]" for i in range(n))]
    # The blur's radius may not exceed half the rectangle's shorter side. The blur too runs
    # only in its time: a recording with dozens of regions otherwise blurs every one of
    # them on every frame (35 minutes for a 7-minute video with 66 regions).
    for i, (x, y, w, h, start, end) in enumerate(regions):
        radius = max(1, min(strength, (min(w, h) - 1) // 2))
        parts.append(f"[c{i}]crop={w}:{h}:{x}:{y},"
                     f"boxblur={radius}:2:enable='between(t,{start},{end})'[b{i}]")
    for i, (x, y, _, _, start, end) in enumerate(regions):
        out = "out" if i == n - 1 else f"v{i + 1}"
        parts.append(f"[v{i}][b{i}]overlay={x}:{y}:enable='between(t,{start},{end})'[{out}]")
    return ";".join(parts)


def blur(video, regions_file, output):
    with open(regions_file) as f:
        regions = regions_from(json.load(f))
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", video,
                    "-filter_complex", filter_graph(regions), "-map", "[out]", "-map", "0:a?",
                    # Every frame with its own time: a screen recording has a variable
                    # rate, which ffmpeg would otherwise make fixed, dropping frames.
                    "-fps_mode", "passthrough", "-c:a", "copy", output], check=True)


def frame(video, seconds, picture):
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-ss", str(float(seconds)),
                    "-i", video, "-frames:v", "1", picture], check=True)


if __name__ == "__main__":
    if len(sys.argv) == 5 and sys.argv[1] == "frame":
        frame(*sys.argv[2:])
    elif len(sys.argv) == 5 and sys.argv[1] == "blur":
        try:
            blur(*sys.argv[2:])
        except ValueError as e:
            sys.exit(f"blur: {e}")
    else:
        sys.exit(__doc__)
