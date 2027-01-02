# Adapted from Box-Hibi/Nextbox-PC (HikibiBox), bc7509b1c1. GPL-3.0.
"""HiKibi JSON-lines worker. The Rust supervisor owns lifetime and cancellation.
Uses yt-dlp's public embedding API; no credentials, cookies or downloads.
"""
import json
import os
import sys
import re
from pathlib import Path
import yt_dlp

class Restricted(ValueError):
    pass


def failure_kind(error):
    # Send categories only. Never send provider messages or signed URLs over IPC.
    for _ in range(5):
        if isinstance(error, (Restricted, yt_dlp.utils.GeoRestrictedError)):
            return "restricted"
        status = getattr(error, 'status', None)
        if status in (401, 403, 429):
            return {401: 'login', 403: 'denied', 429: 'rate'}[status]
        info = getattr(error, "exc_info", None)
        error = (getattr(error, "cause", None) or getattr(error, "__cause__", None)
                 or (info[1] if isinstance(info, tuple) and len(info) > 1 else None))
        if error is None:
            break
    return "unavailable"


class Quiet:
    def debug(self, *_): pass
    def warning(self, *_): pass
    def error(self, *_): pass

root = Path(__file__).resolve().parent
common = dict(quiet=True, no_warnings=True, logger=Quiet(), noplaylist=True,
              cachedir=False, socket_timeout=10, retries=1, extractor_retries=1,
              age_limit=17, skip_download=True,
              # Only direct HTTPS formats are accepted by the native readers.
              extractor_args={'youtube': {'skip': ['hls', 'dash', 'translated_subs'],
                                          'player_skip': ['initial_data']}},
              js_runtimes={'node': {'path': str(root / 'node.exe')}})
# Retain extractor objects, downloaded player scripts and HTTP sessions across tracks.
players = {}

# Preserve the media request context. Never forward cookies or authorization.
def resolve(request):
    target = request['target']
    key = request['mode']
    if not re.fullmatch(r'https://www\.youtube\.com/watch\?v=[A-Za-z0-9_-]{11}', target):
        raise ValueError()
    choices = {
        'audio': 'bestaudio[ext=m4a][protocol=https]/bestaudio[ext=webm][acodec^=opus][protocol=https]/bestaudio[ext=mp3][protocol=https]',
        'eco': 'bestaudio[ext=webm][acodec^=opus][abr<=80][protocol=https]/bestaudio[ext=m4a][abr<=80][protocol=https]/worstaudio[ext=m4a][protocol=https]/worstaudio[ext=webm][acodec^=opus][protocol=https]',
        'high': 'bestaudio[ext=webm][acodec^=opus][protocol=https]/bestaudio[ext=m4a][protocol=https]',
        'offline': 'bestaudio[ext=m4a][protocol=https]',
        'm4a': 'bestaudio[ext=m4a][protocol=https]',
        'opus': 'bestaudio[ext=webm][acodec^=opus][protocol=https]',
        # Compare both kinds of H.264 tracks by quality. A small muxed file
        # must not win solely because it also contains unused audio.
        **{k: f'bestvideo*[ext=mp4][vcodec^=avc][height<={h}][protocol=https]'
           for k,h in [('video',720),('video480',480),('video720',720),('video1080',1080)]}
    }
    if key not in players:
        # A selected-format probe issues a test download before the native
        # reader's GET. Keep probing on retries, offline saves and video.
        selector = choices['audio' if key == 'checked' else key]
        opts = dict(common, check_formats=False if key == 'audio' else 'selected',
                    format=selector)
        if key == 'high':
            opts.update(format='bestaudio[acodec~="^(opus|mp4a)"][ext~="^(webm|m4a)$"][protocol=https]/' + selector,
                        format_sort=['abr'], format_sort_force=True)
        players[key] = yt_dlp.YoutubeDL(opts)
    info = players[key].extract_info(target, download=False)
    if not info or info.get('id') != target[-11:] or info.get('is_live'):
        raise ValueError()
    if (info.get('has_drm') or info.get('is_drm')
            or info.get('availability') not in (None, 'public', 'unlisted')):
        raise Restricted()
    if info.get('vcodec' if key.startswith('video') else 'acodec') in (None, 'none'):
        raise ValueError()
    headers = {name.lower(): value for name, value in (info.get('http_headers') or {}).items()
               if name.lower() in ('user-agent', 'accept', 'accept-language', 'referer', 'origin')
               and isinstance(value, str)}
    size = info.get('filesize')  # Never use filesize_approx for seeking.
    exact = size if type(size) is int and 0 < size <= 8_000_000_000 else None
    return {'id': info['id'], 'url': info['url'], 'headers': headers, 'bytes': exact}

def handle_line(line):
    # Request/response and serialized text must die before waiting on stdin.
    # Module-level loop variables otherwise retain the last response indefinitely.
    try:
        request = json.loads(line)
        if request.get('op') == 'ping':
            response = {'ok': True, 'data': {'pid': os.getpid(), 'version': yt_dlp.version.__version__}}
        else:
            response = {'ok': True, 'data': resolve(request)}
        encoded = json.dumps(response, ensure_ascii=True, separators=(',', ':'))
        if len(encoded) > 8_000_000:
            raise ValueError('response too large')
    except Exception as error:
        encoded = json.dumps({'ok': False, 'reason': failure_kind(error)}, separators=(',', ':'))
    sys.stdout.write(encoded + '\n')
    sys.stdout.flush()

if __name__ == '__main__':
    for line in sys.stdin:
        handle_line(line)
