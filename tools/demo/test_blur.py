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
    good = [{"x": 1, "y": 2, "w": 30, "h": 40, "from": 0.5, "to": 2}]
    assert blur.regions_from(good) == [(1, 2, 30, 40, 0.5, 2.0)]
    for bad in ([], [{"x": 1}], [{**good[0], "w": 0}], [{**good[0], "to": 0.5}], [{**good[0], "x": -1}]):
        with pytest.raises(ValueError):
            blur.regions_from(bad)


def test_small_regions_get_a_radius_ffmpeg_accepts():
    # boxblur refuses a radius above half the shorter side.
    graph = blur.filter_graph([(0, 0, 9, 100, 0, 1)])
    assert "boxblur=4:2" in graph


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


@needs_ffmpeg
def test_keeps_every_frame_of_a_recording_with_a_variable_frame_rate(tmp_path):
    # GNOME's recorder writes a frame only when the screen changes, in bursts, with a time
    # base of 1/10000 s. A first version let ffmpeg turn that into a fixed rate (the
    # average one) and lost a third of a recording's frames. This video is like it: 30
    # frames in its first 0.3 s, then one every half second.
    video = tmp_path / "vfr.mp4"
    subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                    "testsrc2=size=320x240:rate=50:duration=1", "-vf",
                    "setpts='if(lt(N,30),N*0.01,0.3+(N-30)*0.5)/TB'",
                    "-fps_mode", "passthrough", "-video_track_timescale", "10000",
                    "-pix_fmt", "yuv420p", str(video)], check=True)
    regions = tmp_path / "regions.json"
    regions.write_text(json.dumps([{"x": 0, "y": 0, "w": 100, "h": 100, "from": 1, "to": 2}]))
    out = tmp_path / "out.mp4"
    blur.blur(str(video), str(regions), str(out))
    assert frames(out) == frames(video)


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
