"""Tests of blur.py: the checks of the regions, and a real run of ffmpeg on a made-up
video, where a region must be blurred during its time and nowhere else.

    python3 -m pytest tools/demo/test_blur.py
"""
import json
import shutil
import subprocess

import pytest

import blur

needs_ffmpeg = pytest.mark.skipif(shutil.which("ffmpeg") is None, reason="ffmpeg is not installed")


def test_regions_are_checked():
    good = [{"x": 2, "y": 2, "w": 30, "h": 40, "from": 0.5, "to": 2}]
    assert blur.regions_from(good, 320, 240) == [(2, 2, 30, 40, 0.5, 2.0)]
    bad = [[], [{"x": 1}], [{**good[0], "w": 0}], [{**good[0], "to": 0.5}],
           [{**good[0], "x": -1}], [{**good[0], "from": "nan"}], [{**good[0], "to": "inf"}],
           [{**good[0], "x": 320}], [{**good[0], "y": 240}], [{**good[0], "h": 2}]]
    for regions in bad:
        with pytest.raises(ValueError):
            blur.regions_from(regions, 320, 240)


def test_rectangles_are_widened_to_even_pixels_and_cut_to_the_picture():
    # ffmpeg cuts a 4:2:0 picture at even pixels: (1, 1, 99, 99) would lose its last row
    # and column. Widened, the rectangle covers at least what was asked for.
    assert blur.regions_from([{"x": 1, "y": 1, "w": 99, "h": 99, "from": 0, "to": 1}], 320, 240) \
        == [(0, 0, 100, 100, 0.0, 1.0)]
    assert blur.regions_from([{"x": 300, "y": 230, "w": 50, "h": 50, "from": 0, "to": 1}], 320, 240) \
        == [(300, 230, 20, 10, 0.0, 1.0)]


def test_each_region_is_laid_back_during_its_time_only():
    graph = blur.filter_graph([(0, 0, 50, 50, 1, 2), (10, 20, 50, 50, 3, 4)])
    assert graph.startswith("[0:v]split=3[v0][c0][c1]")
    assert "overlay=0:0:enable='between(t,1,2)'[v1]" in graph
    assert "overlay=10:20:enable='between(t,3,4)'[out]" in graph


def detail(path, x, y, w, h):
    """How much the picture changes from pixel to pixel in a rectangle: high for sharp
    text and patterns, low once blurred."""
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", str(path), "-vf",
                          f"crop={w}:{h}:{x}:{y},format=gray", "-f", "rawvideo", "-"],
                         capture_output=True, check=True).stdout
    return sum(abs(raw[i] - raw[i + 1]) for i in range(len(raw) - 1)) / len(raw)


def frames(path):
    return int(subprocess.run(["ffprobe", "-v", "error", "-count_frames", "-select_streams", "v",
                               "-show_entries", "stream=nb_read_frames", "-of", "csv=p=0", str(path)],
                              capture_output=True, text=True, check=True).stdout.strip())


def times(path):
    return subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries",
                           "frame=pts_time", "-of", "csv=p=0", str(path)],
                          capture_output=True, text=True, check=True).stdout.split()


def recording(path):
    """A video like a GNOME screen recording: a frame only on a change, in bursts, at
    times that are no multiple of a frame rate, with a time base of 1/10000 s. Here 30
    frames 13.7 ms apart, then one every 307.1 ms; the picture moves on every frame."""
    subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                    "testsrc2=size=320x240:rate=50:duration=1", "-vf",
                    "settb=1/10000,setpts='if(lt(N,30),N*0.0137,0.5+(N-30)*0.3071)/TB'",
                    "-fps_mode", "passthrough", "-enc_time_base", "filter",
                    "-video_track_timescale", "10000", "-pix_fmt", "yuv420p", str(path)], check=True)


@needs_ffmpeg
def test_keeps_every_frame_at_its_own_time(tmp_path):
    # A first version let ffmpeg turn a recording into a fixed rate (the average one) and
    # lost a third of its frames; the next kept them but moved them by up to 40 ms.
    video = tmp_path / "vfr.mp4"
    recording(video)
    regions = tmp_path / "regions.json"
    regions.write_text(json.dumps([{"x": 0, "y": 0, "w": 100, "h": 100, "from": 1, "to": 2}]))
    out = tmp_path / "out.mp4"
    blur.blur(str(video), str(regions), str(out))
    assert len(times(video)) == 50
    assert times(out) == times(video)


@needs_ffmpeg
@pytest.mark.parametrize("w, h", [(4, 4), (9, 100), (50, 50), (2000, 2000)])
def test_ffmpeg_accepts_the_blur_of_any_rectangle(tmp_path, w, h):
    # The brightness and the colours have different limits on the radius: a 50×50
    # rectangle once failed on the colours, a 9-pixel-wide one on the brightness.
    video = tmp_path / "in.mp4"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                    "testsrc2=size=320x240:rate=10:duration=0.3", "-pix_fmt", "yuv420p",
                    str(video)], check=True)
    regions = tmp_path / "regions.json"
    regions.write_text(json.dumps([{"x": 1, "y": 1, "w": w, "h": h, "from": 0, "to": 1}]))
    blur.blur(str(video), str(regions), str(tmp_path / "out.mp4"))


@needs_ffmpeg
def test_a_still_is_the_frame_on_screen_at_that_time(tmp_path):
    video = tmp_path / "vfr.mp4"
    recording(video)
    # At 0.6 s the frame of 0.5 s is on screen; the next one comes at 0.8071 s.
    on_screen, next_one, asked = (tmp_path / f"{n}.png" for n in ("on", "next", "asked"))
    blur.frame(str(video), 0.5, str(on_screen))
    blur.frame(str(video), 0.81, str(next_one))
    blur.frame(str(video), 0.6, str(asked))
    assert asked.read_bytes() == on_screen.read_bytes()
    assert asked.read_bytes() != next_one.read_bytes()


@needs_ffmpeg
def test_blurs_the_region_during_its_time_and_nothing_else(tmp_path):
    video = tmp_path / "in.mp4"
    # Noise: fine detail everywhere, like small text, so a blur shows in the measure.
    subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                    "nullsrc=size=320x240:rate=10:duration=3,geq=lum='random(1)*255':cb=128:cr=128",
                    "-pix_fmt", "yuv420p", "-crf", "10", str(video)], check=True)
    regions = tmp_path / "regions.json"
    regions.write_text(json.dumps([{"x": 0, "y": 0, "w": 160, "h": 120, "from": 1, "to": 2}]))
    out = tmp_path / "out.mp4"
    blur.blur(str(video), str(regions), str(out))

    def still(path, seconds):
        picture = tmp_path / f"{path.stem}-{seconds}.png"
        blur.frame(str(path), seconds, str(picture))
        return picture

    sharp = detail(still(video, 1.5), 0, 0, 160, 120)
    assert detail(still(out, 1.5), 0, 0, 160, 120) < sharp / 3, "the region is blurred in its time"
    outside = detail(still(video, 1.5), 160, 120, 160, 120)
    assert abs(detail(still(out, 1.5), 160, 120, 160, 120) - outside) < outside / 5, "the rest is not"
    before = detail(still(video, 0.5), 0, 0, 160, 120)
    assert abs(detail(still(out, 0.5), 0, 0, 160, 120) - before) < before / 5, "not before its time"
