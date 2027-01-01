# Dictagram on Linux

The same app, the same look, the same behaviour, from the same code. No fork and no second UI.
Linux targets the 0.2 feature set (the `release/0.2` branch): what 0.2 does on Windows, it does on Linux.
The structure rules of the porting guide (`docs/PORTING.md`, pull request #4) apply here too.

## Where it stands

The library, `dictagram-cli` and the drawing of every surface work. Dictation has a first preview
(`src/bin/linux.rs`, X11 only): hold or tap Right Ctrl, the popup shows the words, and they are pasted into
the program in front. It goes away once the behaviour in `main.rs` is shared with Linux. Tray, settings and
the rest of the app are still to come.

## Decisions

| Subject | Choice | Why |
|---|---|---|
| Build | `x86_64-unknown-linux-musl`, linked with `rust-lld` | One static program for every distribution, which also builds from Windows |
| Dependencies | Rust crates only | No C compiler and no system libraries to build |
| Windows on screen | X11 with `x11rb`; XWayland on Wayland | Exact popup placement and "always on top" |
| Hold-to-talk and typing | XInput2 and XTest on X11; `/dev/input` and `uinput` on Wayland | X11 sessions (such as Mint Cinnamon) need no extra permission |
| Microphone | The sound server's own recorder (PipeWire or PulseAudio) | Already on the desktop, nothing to link |
| Tray and notifications | D-Bus (`StatusNotifierItem`) | No GTK |
| Network | `ureq` with `rustls-graviola`; the system's `curl` or `wget` where graviola cannot run | No OpenSSL |
| Word boundaries | `icu_segmenter` | The dictionaries travel inside the program |
| Math in the engines | `libm` on every system, Windows too | The systems' own `ln`, `exp`, `sin` differ in the last bit, enough to change a comma or a letter |
| Look | The same drawing code and bundled fonts; symbols from Fluent System Icons (MIT) | The pixels come from one code |
| Folders | `~/.local/share/Dictagram` | XDG; portable mode as on Windows |

## What the system imposes

- On Wayland, the global key and typing into other programs need a one-time permission. With it, programs of
  the same user can read the keyboard, so the installer has to say so plainly.
- Stock GNOME (Fedora, for example) shows tray icons only with the AppIndicator extension. Ubuntu has it.
- The menu blur is made by the app from a picture of the screen. It is not tried on Linux yet, and Wayland may
  not allow the picture.
- Thai, Lao, Khmer and Burmese subtitle lines may break a little differently than on Windows.

## Release blockers

- `rustls-graviola` needs AVX2 and ADX, which older processors lack (Haswell and earlier, many Atom and
  Celeron). There the system's `curl` or `wget` downloads instead; without `curl`, a broken download starts
  over. Still to be tried on such a processor.

## Packages

Built by CI and attached to the same `vX.Y.Z` release as Windows, named `Dictagram-Linux-*`:
a `tar.gz` with an install script, `.deb`, `.rpm` and AppImage. Flatpak comes after Wayland works, because its
sandbox stands between the app and the global key. A Linux-only release is never marked latest, so installed
Windows copies keep updating.

## Rules for every change

- Code bound to a system lives in `src/platform/` only.
- CI builds and tests Windows and Linux on every push and pull request.

## Building and trying it

    powershell -File tools\linux.ps1          # from Windows

Output: `dist\Dictagram-Linux-cli-x86_64.tar.gz`.

The dictation preview is one more binary. It records through `parec` and takes the speech models from the
folder named by `DICTAGRAM_MODELS`:

    cargo build --release --target x86_64-unknown-linux-musl --features preview --bin dictagram-linux

To try it on a real desktop without installing Linux (Mint Cinnamon, live, in QEMU): put QEMU in a
`Dictagram-vm\qemu` folder and the Mint ISO next to `Dictagram-vm` (or set `DICTAGRAM_VM` and `DICTAGRAM_ISO`).

    python tools\vm\vm.py up                  # no window; add --window to see the desktop
    python tools\vm\vm.py agent               # once the desktop is up, from another terminal
    python tools\vm\vm.py put dist\Dictagram-Linux-cli-x86_64.tar.gz
    python tools\vm\vm.py sh "tar -xzf *.tar.gz && ./dictagram-cli version"
    python tools\vm\vm.py down

This computer's microphone reaches the virtual machine only with `up --mic`.
