"""Word and character error rates of cli output against refs.tsv, per language."""
import pathlib, sys, unicodedata, collections

refs = {l.split("\t")[0]: l.split("\t")[1:] for l in pathlib.Path(sys.argv[1]).read_text(encoding="utf-8").splitlines() if l}

def norm(s, lang):
    s = unicodedata.normalize("NFKC", s)
    if lang in ("tr", "az"):
        s = s.replace("İ", "i").replace("I", "ı")
    s = s.lower().replace("ي", "ی").replace("ك", "ک").replace("\u200c", " ")
    s = "".join(c for c in s if not unicodedata.category(c).startswith(("P", "M", "S")))
    return " ".join(s.split())

def dist(a, b):
    row = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        prev, row[0] = row[0], i
        for j, y in enumerate(b, 1):
            prev, row[j] = row[j], min(row[j] + 1, row[j - 1] + 1, prev + (x != y))
    return row[-1]

acc = collections.defaultdict(lambda: [0] * 8)
for line in pathlib.Path(sys.argv[2]).read_text(encoding="utf-8").splitlines():
    name, lang, p, audio_ms, ms, text = line.split("\t")[:6]
    truth, ref = refs[name]
    r, h = norm(ref, truth), norm(text, truth)
    a = acc[truth]
    a[0] += dist(r.split(), h.split()); a[1] += len(r.split())
    a[2] += dist(r.replace(" ", ""), h.replace(" ", "")); a[3] += len(r.replace(" ", ""))
    a[4] += lang == truth; a[5] += 1; a[6] += int(audio_ms); a[7] += int(ms)
for lang, a in acc.items():
    print(f"{lang}: clips={a[5]} lang_ok={a[4]}/{a[5]} WER={100*a[0]/a[1]:.1f}% CER={100*a[2]/a[3]:.1f}% "
          f"audio={a[6]/1000:.0f}s compute={a[7]/1000:.1f}s speed={a[6]/max(a[7],1):.0f}x")
