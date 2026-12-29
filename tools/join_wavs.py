"""join_wavs.py out.wav in1.wav in2.wav ... : one 16 kHz mono file with a second of silence between the parts."""
import array, struct, sys, wave

def read(path):
    b = open(path, "rb").read()
    at, fmt, pcm = 12, None, None
    while at + 8 <= len(b):
        name, size = b[at:at + 4], struct.unpack("<I", b[at + 4:at + 8])[0]
        body = b[at + 8:at + 8 + size]
        if name == b"fmt ":
            fmt = struct.unpack("<HHI", body[:8]) + (struct.unpack("<H", body[14:16])[0],)
        if name == b"data":
            pcm = body
        at += 8 + size + (size & 1)
    kind, channels, rate, bits = fmt
    if bits == 16:
        x = [v / 32768 for v in array.array("h", pcm[:len(pcm) // 2 * 2])]
    else:  # 32-bit float
        x = list(array.array("f", pcm[:len(pcm) // 4 * 4]))
    x = x[::channels]
    n = int(len(x) * 16000 / rate)
    return [x[min(len(x) - 1, int(i * rate / 16000))] for i in range(n)]

out = []
for p in sys.argv[2:]:
    out += read(p) + [0.0] * 16000
w = wave.open(sys.argv[1], "wb")
w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
w.writeframes(array.array("h", [max(-32768, min(32767, int(v * 32767))) for v in out]).tobytes())
w.close()
