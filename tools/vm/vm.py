#!/usr/bin/env python3
"""A throwaway Linux Mint Cinnamon desktop to try Dictagram on, from Windows.

QEMU runs the live ISO: nothing is installed and nothing is kept. Only Python is needed.

  python tools/vm/vm.py up [--window] [--mic]
                                       start the desktop, with no window unless --window; `down` ends it
  python tools/vm/vm.py agent          once the desktop shows: let this script run commands in it
  python tools/vm/vm.py put FILE...    copy files into the VM's ~/dg
  python tools/vm/vm.py get FILE OUT   copy a file of the VM's ~/dg back here
  python tools/vm/vm.py sh "COMMAND"   run a command in the VM and print what it says
  python tools/vm/vm.py sh -f FILE     run a script file there
  python tools/vm/vm.py shot OUT.png   picture of the VM's screen
  python tools/vm/vm.py keys ctrl+alt+t
  python tools/vm/vm.py hold ctrl_r 2  hold a key down for so many seconds
  python tools/vm/vm.py type "text"
  python tools/vm/vm.py click X Y
  python tools/vm/vm.py down

DICTAGRAM_VM names the folder with qemu\\ and the shared files (default: a Dictagram-vm folder at the
root of a drive, else in your user folder); DICTAGRAM_ISO names the Mint ISO (default: the newest
linuxmint*cinnamon*.iso in that folder or next to it).
"""
import functools
import glob
import http.server
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time

def folder():
    if os.environ.get("DICTAGRAM_VM"):
        return os.environ["DICTAGRAM_VM"]
    for drive in "CDEFG":
        if os.path.isdir(f"{drive}:\\Dictagram-vm"):
            return f"{drive}:\\Dictagram-vm"
    return os.path.join(os.path.expanduser("~"), "Dictagram-vm")


HOME = folder()
SHARE = os.path.join(HOME, "share")
HTTP = 8765
QMP = 4444
HERE = os.path.dirname(os.path.abspath(__file__))


def iso():
    named = os.environ.get("DICTAGRAM_ISO")
    found = [named] if named else sorted(
        (path for place in (HOME, os.path.dirname(HOME))
         for path in glob.glob(os.path.join(place, "linuxmint*cinnamon*.iso"))),
        key=os.path.basename)
    if not found or not os.path.isfile(found[-1]):
        sys.exit("No Linux Mint ISO: set DICTAGRAM_ISO to its path.")
    return found[-1]


class Serve(http.server.SimpleHTTPRequestHandler):
    """The VM reaches this at 10.0.2.2: files, the next command to run, and its answer."""

    def log_message(self, *args):
        pass

    def reply(self, body):
        self.send_response(200)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path != "/next":
            return super().do_GET()
        waiting = sorted(glob.glob(os.path.join(SHARE, "_q", "*.sh")))
        body = b""
        if waiting:
            with open(waiting[0], "rb") as f:
                body = f.read()
            os.remove(waiting[0])
        self.reply(body)

    def do_POST(self):
        name = self.path.removeprefix("/out/")
        if not name.isdigit():
            return self.send_error(404)
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        part = os.path.join(SHARE, "_r", name + ".part")
        with open(part, "wb") as f:
            f.write(body)
        os.replace(part, os.path.join(SHARE, "_r", name + ".txt"))
        self.reply(b"")


def up(args):
    for folder in ("_q", "_r", "files"):
        shutil.rmtree(os.path.join(SHARE, folder), ignore_errors=True)
        os.makedirs(os.path.join(SHARE, folder))
    with open(os.path.join(HERE, "agent.sh"), "rb") as f:
        script = f.read().replace(b"\r\n", b"\n")
    with open(os.path.join(SHARE, "agent.sh"), "wb") as f:
        f.write(script)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", HTTP), functools.partial(Serve, directory=SHARE))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    # without --mic the VM hears nothing of this computer
    audio = "dsound,id=a0" if "--mic" in args else "none,id=a0"
    qemu = [
        os.path.join(HOME, "qemu", "qemu-system-x86_64.exe"),
        "-name", "Dictagram test (Linux Mint)",
        "-accel", "whpx", "-machine", "q35", "-cpu", "max", "-smp", "4", "-m", "4096",
        "-cdrom", iso(), "-boot", "d",
        "-vga", "none", "-device", "virtio-vga,xres=1280,yres=800", "-display", "gtk" if "--window" in args else "none",
        "-device", "qemu-xhci", "-device", "usb-tablet",
        "-nic", "user,model=virtio-net-pci",
        "-audiodev", audio, "-device", "intel-hda", "-device", "hda-duplex,audiodev=a0",
        "-qmp", f"tcp:127.0.0.1:{QMP},server=on,wait=off",
    ]
    sys.exit(subprocess.call(qemu))


def qmp(*commands):
    with socket.create_connection(("127.0.0.1", QMP), 10) as s, s.makefile("rw", encoding="utf-8") as f:
        def ask(command):
            f.write(json.dumps(command) + "\n")
            f.flush()
            while True:
                answer = json.loads(f.readline())
                if "error" in answer:
                    sys.exit(f"qemu: {answer['error']['desc']}")
                if "return" in answer:
                    return answer

        f.readline()  # greeting
        ask({"execute": "qmp_capabilities"})
        for command in commands:
            if isinstance(command, float):
                time.sleep(command)
            else:
                ask(command)


NAMES = {"enter": "ret", "space": "spc", "super": "meta_l", "win": "meta_l", "rctrl": "ctrl_r", "del": "delete"}
PLAIN = dict(zip(" -=[];'`\\,./\n\t", ["spc", "minus", "equal", "bracket_left", "bracket_right", "semicolon", "apostrophe",
                                        "grave_accent", "backslash", "comma", "dot", "slash", "ret", "tab"]))
SHIFTED = dict(zip('!@#$%^&*()_+{}:"~|<>?', ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "minus", "equal",
                                             "bracket_left", "bracket_right", "semicolon", "apostrophe",
                                             "grave_accent", "backslash", "comma", "dot", "slash"]))


def press(*keys):
    return {"execute": "send-key", "arguments": {"keys": [{"type": "qcode", "data": NAMES.get(k, k)} for k in keys]}}


def key_event(key, down):
    data = {"down": down, "key": {"type": "qcode", "data": NAMES.get(key, key)}}
    return {"execute": "input-send-event", "arguments": {"events": [{"type": "key", "data": data}]}}


def typing(text):
    out = []
    for c in text:
        if c.isascii() and c.isalnum():
            out.append(press("shift", c.lower()) if c.isupper() else press(c))
        elif c in PLAIN:
            out.append(press(PLAIN[c]))
        elif c in SHIFTED:
            out.append(press("shift", SHIFTED[c]))
        else:
            sys.exit(f"cannot type {c!r}: send such text as a file")
        out.append(0.02)
    return out


def shot(path):
    path = os.path.abspath(path)
    qmp({"execute": "screendump", "arguments": {"filename": path, "format": "png"}})
    return path


def click(x, y):
    picture = shot(os.path.join(SHARE, "_screen.png"))
    with open(picture, "rb") as f:
        width, height = struct.unpack(">II", f.read(24)[16:24])

    def send(*events):
        return {"execute": "input-send-event", "arguments": {"events": list(events)}}

    def axis(name, value, size):
        return {"type": "abs", "data": {"axis": name, "value": value * 32767 // size}}

    def button(down):
        return {"type": "btn", "data": {"down": down, "button": "left"}}

    qmp(send(axis("x", x, width), axis("y", y, height)), 0.05, send(button(True)), 0.05, send(button(False)))


def sh(command, wait=180):
    number = str(time.time_ns())
    part = os.path.join(SHARE, "_q", number + ".part")
    with open(part, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"#id:{number}\ncd ~/dg 2>/dev/null\n{command}\n")
    os.replace(part, os.path.join(SHARE, "_q", number + ".sh"))
    answer = os.path.join(SHARE, "_r", number + ".txt")
    end = time.time() + wait
    while not os.path.exists(answer):
        if time.time() > end:
            sys.exit("no answer from the VM (is the agent running there?)")
        time.sleep(0.3)
    with open(answer, encoding="utf-8", errors="replace") as f:
        sys.stdout.write(f.read())


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    what, args = sys.argv[1], sys.argv[2:]
    if what == "up":
        up(args)
    elif what == "agent":
        qmp(press("ctrl", "alt", "t"), 4.0, *typing(f"wget -qO- http://10.0.2.2:{HTTP}/agent.sh | bash\n"))
        sh("echo the VM is listening", wait=30)
    elif what == "put":
        names = []
        for source in args:
            name = os.path.basename(source)
            shutil.copyfile(source, os.path.join(SHARE, "files", name))
            names.append(name)
        sh("mkdir -p ~/dg && cd ~/dg && " + " && ".join(
            f"wget -qO '{n}' 'http://10.0.2.2:{HTTP}/files/{n}' && chmod 755 '{n}'" for n in names) + " && ls -l", wait=600)
    elif what == "get":
        number = str(time.time_ns())
        sh(f"wget -qO- --post-file='{args[0]}' http://10.0.2.2:{HTTP}/out/{number}", wait=600)
        shutil.move(os.path.join(SHARE, "_r", number + ".txt"), args[1])
    elif what == "sh":
        if args[:1] == ["-f"]:  # a script file, to keep the host's shell from reading it
            with open(args[1], encoding="utf-8-sig") as f:
                sh(f.read(), wait=900)
        else:
            sh(" ".join(args))
    elif what == "shot":
        print(shot(args[0]))
    elif what == "keys":
        qmp(press(*args[0].split("+")))
    elif what == "hold":
        qmp(key_event(args[0], True), float(args[1]), key_event(args[0], False))
    elif what == "type":
        qmp(*typing(" ".join(args)))
    elif what == "click":
        click(int(args[0]), int(args[1]))
    elif what == "down":
        qmp({"execute": "quit"})
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
