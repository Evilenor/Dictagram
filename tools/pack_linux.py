"""Packs the Linux program with nothing but Python, on Windows or Linux:

    Dictagram-Linux-x86_64-Portable.tar.gz  a folder to carry: portable.txt keeps everything inside it
    Dictagram-Linux-x86_64-Setup.run        one installer for every distribution, per user, no root
    Dictagram-Linux-x86_64.deb              for Debian, Ubuntu, Mint and their relatives

    python tools/pack_linux.py BUILT OUT

BUILT holds dictagram-linux and dictagram-cli (target/<triple>/release); OUT gets the packages.
"""
import gzip
import io
import re
import sys
import tarfile
from pathlib import Path

root = Path(__file__).resolve().parent.parent

# what travels with the program, under the names the Windows portable folder uses
LICENCES = [
    ("LICENSE.txt", "LICENSE"),
    ("LICENSE-APACHE.txt", "engine/LICENSE"),
    ("LICENSE-OFL.txt", "assets/fonts/OFL.txt"),
    ("LICENSE-ICONS.txt", "assets/fonts/Icons-LICENSE.txt"),
    ("NOTICE.txt", "assets/telegram/NOTICE.txt"),
]


def text(path):
    # a checkout on Windows may carry CRLF, which sh does not take
    return (root / path).read_bytes().replace(b"\r\n", b"\n")


def tarred(files):
    """A tar.gz of (name, bytes, mode). Windows has no "executable" mark, so it is set here."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.GNU_FORMAT) as tar:
        folders = {"."}
        for name, data, mode in files:
            parts = name.split("/")
            for depth in range(1, len(parts)):
                folder = "/".join(parts[:depth])
                if folder not in folders:
                    folders.add(folder)
                    info = tarfile.TarInfo(folder)
                    info.type, info.mode = tarfile.DIRTYPE, 0o755
                    tar.addfile(info)
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), mode
            tar.addfile(info, io.BytesIO(data))
    return gzip.compress(raw.getvalue(), mtime=0)


def ar(members):
    """The outer file of a .deb."""
    blob = b"!<arch>\n"
    for name, data in members:
        blob += f"{name:<16}{0:<12}{0:<6}{0:<6}{'100644':<8}{len(data):<10}`\n".encode()
        blob += data + b"\n" * (len(data) % 2)
    return blob


def main():
    built, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    version = re.search(r'^version = "(.+?)"', (root / "Cargo.toml").read_text("utf-8"), re.M).group(1)
    app = (built / "dictagram-linux").read_bytes()
    cli = (built / "dictagram-cli").read_bytes()
    desktop = text("packaging/linux/dictagram.desktop")
    icon = (root / "assets/Icon/Dictagram-256.png").read_bytes()
    licences = [(name, text(path), 0o644) for name, path in LICENCES]
    programs = [("dictagram", app, 0o755), ("dictagram-cli", cli, 0o755)]

    portable = programs + [("portable.txt", text("packaging/linux/portable.txt"), 0o644)] + licences
    (out / "Dictagram-Linux-x86_64-Portable.tar.gz").write_bytes(
        tarred([(f"Dictagram/{name}", data, mode) for name, data, mode in portable])
    )

    installed = programs + licences + [
        ("install.sh", text("packaging/linux/install.sh"), 0o755),
        ("dictagram.desktop", desktop, 0o644),
        ("dictagram.png", icon, 0o644),
    ]
    (out / "Dictagram-Linux-x86_64-Setup.run").write_bytes(text("packaging/linux/setup.sh") + tarred(installed))

    files = [
        ("./usr/bin/dictagram", app, 0o755),
        ("./usr/bin/dictagram-cli", cli, 0o755),
        ("./usr/share/applications/dictagram.desktop", desktop, 0o644),
        ("./usr/share/icons/hicolor/256x256/apps/dictagram.png", icon, 0o644),
        ("./usr/share/doc/dictagram/copyright", text("LICENSE"), 0o644),
    ] + [(f"./usr/share/doc/dictagram/{name}", data, mode) for name, data, mode in licences[1:]]
    # "~preview" sorts before the plain number, so the finished version installs over this one
    control = f"""Package: dictagram
Version: {version}~preview
Architecture: amd64
Maintainer: Evilenor <https://github.com/Evilenor>
Installed-Size: {sum(len(data) for _, data, _ in files) // 1024 + 1}
Depends: pulseaudio-utils
Recommends: curl
Section: utils
Priority: optional
Homepage: https://github.com/Evilenor/Dictagram
Description: offline dictation and transcription
 Tap or hold Right Ctrl, speak, and the words are typed where you are.
 Everything is recognised on this computer.
""".encode()
    (out / "Dictagram-Linux-x86_64.deb").write_bytes(ar([
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", tarred([("./control", control, 0o644)])),
        ("data.tar.gz", tarred(files)),
    ]))


if __name__ == "__main__":
    main()
