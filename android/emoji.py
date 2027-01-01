#!/usr/bin/env python3
"""Makes the keyboard's emoji data from Unicode's own files.

    python android/emoji.py

Writes
  app/src/main/assets/emoji/list.txt     every emoji, one line per group, without skin tones
  app/src/main/assets/emoji/toned.txt    those that take a skin tone
  app/src/main/assets/emoji/sources.txt  "<code> <bytes> <git blob id>" of each file in emoji-words
  emoji-words/<code>                     "<emoji> TAB name|search word|search word", downloaded by the app

The word files are fetched by the app from a pinned commit (see Emojis.kt): after they change, commit
them first, then point Emojis.FROM at that commit.
"""
import hashlib
import json
import re
import sys
import tempfile
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "app/src/main/assets/emoji"
WORDS = HERE / "emoji-words"
LAYOUTS = HERE / "app/src/main/java/io/github/evilenor/dictagram/Layouts.kt"
EMOJI = "17.0"
CLDR = "48.0.0"
TEST = f"https://unicode.org/Public/{EMOJI}.0/emoji/emoji-test.txt"
CLDR_JSON = f"https://raw.githubusercontent.com/unicode-org/cldr-json/{CLDR}/cldr-json/"
PARTS = (("cldr-annotations-full/annotations", "annotations"),
         ("cldr-annotations-derived-full/annotationsDerived", "annotationsDerived"))
# where CLDR files a keyboard's language under another name
OTHER = {"tl": "fil"}
CACHE = Path(tempfile.gettempdir()) / "dictagram-emoji"


def get(url):
    kept = CACHE / hashlib.sha1(url.encode()).hexdigest()
    if kept.exists():
        return kept.read_text(encoding="utf-8")
    with urllib.request.urlopen(url, timeout=120) as answer:
        text = answer.read().decode("utf-8")
    CACHE.mkdir(exist_ok=True)
    kept.write_text(text, encoding="utf-8", newline="")
    return text


def bare(face):
    return face.replace("\ufe0f", "")


def emoji():
    """The groups of Unicode's list, and which emoji take one skin tone right after their first sign."""
    groups, toned = [], set()
    for line in get(TEST).splitlines():
        if line.startswith("# group: "):
            groups.append((line[9:], []))
            continue
        if "; fully-qualified" not in line or groups[-1][0] == "Component":
            continue
        points = [int(p, 16) for p in line.split(";")[0].split()]
        tones = [i for i, p in enumerate(points) if 0x1F3FB <= p <= 0x1F3FF]
        if tones == [1]:
            toned.add(bare("".join(map(chr, points[:1] + points[2:]))))
        if not tones:
            groups[-1][1].append("".join(map(chr, points)))
    return [faces for _, faces in groups if faces], toned


def annotations(code):
    """CLDR's names and search words: the written ones, and the derived ones (flags, jobs, families)."""
    found = {}
    for folder, key in PARTS:
        try:
            data = json.loads(get(f"{CLDR_JSON}{folder}/{code}/annotations.json"))
        except urllib.error.HTTPError as e:
            if e.code == 404:
                continue
            raise
        for face, what in data[key]["annotations"].items():
            found[bare(face)] = what
    return found


def said(what):
    """The name first, then the other search words, each once. Their capitals are left to the app, which knows
    how each language lowers them (the Turkish I is not the English one)."""
    out = []
    for phrase in list(what.get("tts", [])) + list(what.get("default", [])):
        phrase = " ".join(phrase.replace("|", " ").split())
        if phrase and phrase not in out:
            out.append(phrase)
    return "|".join(out)


def blob(data):
    return hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest()


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(text.encode("utf-8"))


def main():
    groups, toned = emoji()
    codes = re.findall(r'\(\s*"([a-z]{2,3})",\s*"', LAYOUTS.read_text(encoding="utf-8"))
    faces = [face for some in groups for face in some]
    write(OUT / "list.txt", "".join(" ".join(some) + "\n" for some in groups))
    write(OUT / "toned.txt", " ".join(f for f in faces if bare(f) in toned) + "\n")
    with ThreadPoolExecutor(8) as pool:
        every = dict(zip(codes, pool.map(lambda c: annotations(OTHER.get(c, c)), codes)))
    sources, missing = [], []
    for code, found in sorted(every.items()):
        lines = [f"{face}\t{words}\n" for face in faces if (words := said(found.get(bare(face), {})))]
        # a handful of names is no search worth offering
        if len(lines) < len(faces) // 3:
            missing.append(f"{code}({len(lines)})")
            continue
        data = "".join(lines).encode("utf-8")
        write(WORDS / code, data.decode("utf-8"))
        sources.append(f"{code} {len(data)} {blob(data)}\n")
    write(OUT / "sources.txt", "".join(sources))
    print(f"{len(faces)} emoji in {len(groups)} groups, {len(toned)} take a tone; {len(sources)} languages")
    print("without names:", " ".join(missing) or "none")


if __name__ == "__main__":
    sys.exit(main())
