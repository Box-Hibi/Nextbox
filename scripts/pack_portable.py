"""Build the portable executable's private runtime inputs, without changing dist/."""
from pathlib import Path
from hashlib import sha256
import gzip
import json

src = Path("dist/motor")
dest = Path("dist-embedded")
dest.mkdir(exist_ok=True)
entries = []
for file in src.rglob("*"):
    if file.is_file() and "__pycache__" not in file.parts:
        entries.append((file.relative_to(src).as_posix(), file))
entries.append(("OFL.txt", Path("assets/OFL.txt")))
names = {path for path, _ in entries}
assert {"node.exe", "python/python.exe", "python/python314.dll", "extractor_worker.py"} <= names
assert len(names) == len(entries)
index = []
with (dest/"motor.gz").open("wb") as raw:
    with gzip.GzipFile(filename="", fileobj=raw, mode="wb", mtime=0, compresslevel=5) as stream:
        for path, file in sorted(entries):
            assert ".." not in path.split("/") and ":" not in path
            with file.open("rb") as inp:
                digest = sha256()
                size = 0
                for block in iter(lambda: inp.read(131072), b""):
                    size += len(block)
                    digest.update(block)
                    stream.write(block)
                index.append([path, size, digest.hexdigest()])
(dest/"files.json").write_bytes(json.dumps(index, separators=(",", ":")).encode())
print("Portable runtime files", len(index))
