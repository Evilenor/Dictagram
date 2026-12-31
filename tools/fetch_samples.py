"""Take the first few FLEURS test clips (public, CC BY 4.0) per language: the audio archive is read as a
stream and the download stops once enough clips are out."""
import pathlib, sys, tarfile, urllib.request

out = pathlib.Path(sys.argv[1]); out.mkdir(parents=True, exist_ok=True)
per_lang = int(sys.argv[2])
base = "https://huggingface.co/datasets/google/fleurs/resolve/main/data"

def open_url(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "tinyasr-dictate-test"}), timeout=90)

refs = []
only = sys.argv[3].split(",") if len(sys.argv) > 3 else None   # e.g. "fa": just those languages
for lang, cfg in [("fa", "fa_ir"), ("tr", "tr_tr"), ("az", "az_az"), ("en", "en_us")]:
    if only and lang not in only:
        continue
    try:
        texts = {}
        for line in open_url(f"{base}/{cfg}/test.tsv").read().decode("utf-8").splitlines():
            cols = line.split("\t")
            texts[cols[1]] = cols[2]
        n = 0
        with open_url(f"{base}/{cfg}/audio/test.tar.gz") as resp, tarfile.open(fileobj=resp, mode="r|gz") as tar:
            for m in tar:
                name = m.name.rsplit("/", 1)[-1]
                if not m.isfile() or name not in texts:
                    continue
                saved = f"{lang}_{n:02d}.wav"   # our own name: nothing from the archive is used as a path
                (out / saved).write_bytes(tar.extractfile(m).read())
                refs.append(f"{saved}\t{lang}\t{texts[name]}")
                print(saved, "ok", flush=True)
                n += 1
                if n == per_lang:
                    break
    except Exception as e:
        print(lang, "failed:", e, flush=True)
    (out / "refs.tsv").write_text("\n".join(refs) + "\n", encoding="utf-8")
print("saved", len(refs))
