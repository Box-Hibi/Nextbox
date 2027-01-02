"""Offline contract tests for the resident extractor. Never requests media."""
import io
import json
import sys
from contextlib import redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bridge"))
import extractor_worker as worker


class Probe:
    def __init__(self, opts):
        self.opts = opts
        self.drm = False
        self.size = 123
        self.status = None

    def extract_info(self, target, download=False):
        assert not download
        if self.status:
            error = OSError("private failure text")
            error.status = self.status
            raise error
        return {
            "id": target[-11:], "url": "https://example.invalid/sample",
            "has_drm": self.drm, "acodec": "aac", "vcodec": "avc1.42E01E",
            "filesize": self.size, "filesize_approx": 999,
            "http_headers": {"User-Agent": "unit", "Authorization": "dummy", "Cookie": "dummy"},
        }


def check_failure(request, reason):
    buf = io.StringIO()
    with redirect_stdout(buf):
        worker.handle_line(json.dumps(request))
    assert json.loads(buf.getvalue()) == {"ok": False, "reason": reason}


if __name__ == "__main__":
    worker.yt_dlp.YoutubeDL = Probe
    for mode, first in [("audio", "m4a"), ("checked", "m4a"), ("offline", "m4a"), ("m4a", "m4a"), ("opus", "webm")]:
        request = dict(mode=mode, target="https://www.youtube.com/watch?v=abcdefghijk")
        reply = worker.resolve(request)
        assert reply["headers"] == {"user-agent": "unit"}
        assert reply["bytes"] == 123
        probe = worker.players[mode]
        assert probe.opts["format"].startswith("bestaudio[ext=" + first + "]")
        assert probe.opts["check_formats"] == (False if mode == "audio" else "selected")
        assert {"dash", "hls"} <= set(probe.opts["extractor_args"]["youtube"]["skip"])
        for bad in [None, -1, 0, 8_000_000_001, True, "123"]:
            probe.size = bad
            assert worker.resolve(request)["bytes"] is None
        probe.drm = True
        check_failure(request, "restricted")
        for code, category in [(401, "login"), (403, "denied"), (429, "rate"), (503, "unavailable")]:
            probe.status = code
            check_failure(request, category)
    print("PASS: audio selection, exact size, filtered headers and restricted/error handling")

    for mode in ("video", "video480", "video720", "video1080"):
        req = dict(mode=mode, target="https://www.youtube.com/watch?v=abcdefghijk")
        assert worker.resolve(req)["bytes"] == 123
        v = worker.players[mode]
        assert v.opts["check_formats"] == "selected"
        limit = mode[5:] or "720"
        assert v.opts["format"] == f"bestvideo*[ext=mp4][vcodec^=avc][height<={limit}][protocol=https]"
        v.drm = True
        check_failure(req, "restricted")
    print("PASS: quality limits across muxed and video-only H264 and restricted formats")

    for mode in ("eco","high"):
        req = dict(mode=mode, target="https://www.youtube.com/watch?v=abcdefghijk")
        assert worker.resolve(req)["bytes"] == 123
        opts = worker.players[mode].opts
        assert opts["format_sort"] == ["abr"] if mode == "high" else "[abr<=80]" in opts["format"]
        worker.players[mode].drm = True
        check_failure(req, "restricted")
