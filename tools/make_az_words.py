"""Builds android/dictionaries/az_50k.txt, the Azerbaijani list behind the keyboard's word suggestions.

The other languages come from FrequencyWords, which has no Azerbaijani. This one is counted from the
AzTC corpus and published by LocalDoc under the MIT license:
https://huggingface.co/datasets/LocalDoc/azerbaijani_words_frequency

Run: python tools/make_az_words.py   (needs pyarrow)
"""
import io
import json
import pathlib
import urllib.request

import pyarrow.parquet as parquet

NAME = "LocalDoc/azerbaijani_words_frequency"
LETTERS = set("abcçdeəfgğhxıijkqlmnoöprsştuüvyz")
MOST = 50_000


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "dictagram-words"})
    with urllib.request.urlopen(request, timeout=120) as answer:
        return answer.read()


def main():
    revision = json.loads(get(f"https://huggingface.co/api/datasets/{NAME}"))["sha"]
    files = json.loads(get(f"https://huggingface.co/api/datasets/{NAME}/tree/{revision}/data"))
    counts = {}
    for entry in files:
        if not entry["path"].endswith(".parquet"):
            continue
        table = parquet.read_table(io.BytesIO(get(
            f"https://huggingface.co/datasets/{NAME}/resolve/{revision}/{entry['path']}")))
        for word, count in zip(table.column("Word").to_pylist(), table.column("Frequency").to_pylist()):
            if not word:
                continue
            # capitals as the language has them: İ is i, I is ı
            word = word.replace("İ", "i").replace("I", "ı").lower()
            if set(word) <= LETTERS and (len(word) > 1 or word == "o"):
                counts[word] = counts.get(word, 0) + int(count)
    best = sorted(counts.items(), key=lambda pair: (-pair[1], pair[0]))[:MOST]
    out = pathlib.Path(__file__).resolve().parent.parent / "android" / "dictionaries" / "az_50k.txt"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("".join(f"{word} {count}\n" for word, count in best), encoding="utf-8", newline="\n")
    print(f"revision {revision}: {len(best)} words, {out.stat().st_size} bytes")


if __name__ == "__main__":
    main()
