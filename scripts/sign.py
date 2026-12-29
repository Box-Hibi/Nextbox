"""Sign a verified private release. Keep the encrypted PEM outside the checkout."""
import argparse
import base64
import json
from pathlib import Path
import re
import subprocess
import tempfile

parser = argparse.ArgumentParser()
parser.add_argument("key", type=Path)
parser.add_argument("version")
parser.add_argument("asset", type=int)
parser.add_argument("bytes", type=int)
parser.add_argument("sha256")
parser.add_argument("--password-file", type=Path)
args = parser.parse_args()
if not (re.fullmatch(r"\d+\.\d+\.\d+", args.version)
        and 0 < args.bytes <= 400000000 and args.asset > 0
        and re.fullmatch(r"[0-9a-fA-F]{64}", args.sha256)):
    parser.error("Invalid version or release metadata")
data = json.dumps(dict(version=args.version, asset=args.asset, bytes=args.bytes,
                       sha256=args.sha256.lower()), separators=(",", ":")).encode()
opts = ["-passin", "file:" + str(args.password_file)] if args.password_file else []
with tempfile.TemporaryDirectory() as tmp:
    msg = Path(tmp) / "manifest"
    msg.write_bytes(data)
    sig = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin",
                                   "-inkey", args.key, *opts, "-in", msg])
    signature = Path(tmp) / "sig"
    signature.write_bytes(sig)
    pub = Path(tmp) / "pub.der"
    key = (Path(__file__).resolve().parents[1] / "assets/actualizaciones.pub").read_text()
    pub.write_bytes(bytes.fromhex("302a300506032b6570032100") + base64.b64decode(key))
    subprocess.run(["openssl", "pkeyutl", "-verify", "-pubin", "-keyform", "DER",
                    "-inkey", pub, "-rawin", "-in", msg, "-sigfile", signature], check=True)
    Path("windows.sig").write_bytes(base64.b64encode(sig) + b"\n" + data)
