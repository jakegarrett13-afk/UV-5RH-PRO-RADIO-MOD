"""Install the optional third-party tools into .tools/ from their official sources.

- Dire Wolf 1.8.1 (GPL-2.0) for `check_aprs_vectors.py`, which decodes the
  APRS test WAV files with `atest.exe`. The Windows build is downloaded from the
  official GitHub release and checked against a known SHA-256.
- Unicorn 2.1.4 (GPL-2.0) for the emulation tools, installed with pip into
  .tools/python.

Neither is needed to build or flash the firmware.
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import sys
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent.parent
TOOLS = ROOT / ".tools"
DIREWOLF_URL = "https://github.com/wb2osz/direwolf/releases/download/1.8.1/direwolf-1.8.1-a231971_x86_64.zip"
DIREWOLF_SHA256 = "5389257646882f8c86cf598c1d403fd3400fa915ca70b1843cd61cc43656a1fa"
UNICORN = "unicorn==2.1.4"


def install_direwolf():
    folder = TOOLS / "direwolf-1.8.1"
    folder.mkdir(parents=True, exist_ok=True)
    archive = folder / "release.zip"
    if not archive.exists() or hashlib.sha256(archive.read_bytes()).hexdigest() != DIREWOLF_SHA256:
        print(f"Downloading {DIREWOLF_URL}")
        with urllib.request.urlopen(DIREWOLF_URL) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != DIREWOLF_SHA256:
            raise SystemExit("Dire Wolf download does not match the expected SHA-256")
        archive.write_bytes(data)
    with zipfile.ZipFile(archive) as z:
        for entry in z.namelist():
            name = Path(entry).name
            if name in ("atest.exe", "decode_aprs.exe"):
                (folder / name).write_bytes(z.read(entry))
    print(f"Dire Wolf ready: {folder / 'atest.exe'}")


def install_unicorn():
    target = TOOLS / "python"
    subprocess.run([sys.executable, "-m", "pip", "install", "--upgrade", "--target", str(target), UNICORN], check=True)
    print(f"Unicorn ready: {target}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--only", choices=("direwolf", "unicorn"), help="Install just one tool")
    args = p.parse_args()
    if args.only in (None, "direwolf"):
        install_direwolf()
    if args.only in (None, "unicorn"):
        install_unicorn()


if __name__ == "__main__":
    main()
