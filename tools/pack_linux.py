"""Packs the Linux program. Windows file systems have no "executable" mark, so it is set here.

    python tools/pack_linux.py OUT.tar.gz PROGRAM... -- OTHER...
"""
import os
import sys
import tarfile

out, *names = sys.argv[1:]
split = names.index("--")
with tarfile.open(out, "w:gz") as tar:
    for number, path in enumerate(names):
        if number == split:
            continue

        def mark(info, mode=0o755 if number < split else 0o644):
            info.mode, info.uid, info.gid, info.uname, info.gname = mode, 0, 0, "", ""
            return info

        tar.add(path, arcname=os.path.basename(path), filter=mark)
