# Porting Dictagram to macOS

The goal is **one codebase**. A change to dictation, translation, file transcription or the look of the app is written once and builds on every system. Extra work is needed only when a change touches the operating system itself, and then CI says so.

## Where the code stands

Portable or nearly so (keep it shared):

- `engine/` (it already has Apple paths in `kernels.rs`), `asr.rs`, `json.rs`, `wav.rs`, `subs.rs`, `words.rs`, `jobs.rs`, `worker.rs`, `downloads.rs`
- the drawing of every surface: `settings.rs`, `overlay.rs`, `popup.rs`, `glow.rs`, `onboard.rs`, `about.rs`, `words_ui.rs`, `render.rs`, `mark.rs`, and most of `canvas.rs`

Bound to Windows today:

| Module | What it does | On macOS |
|---|---|---|
| `main.rs` | app logic, event loop, hold-to-talk key, tray | `NSApplication`, menu bar item, event tap |
| `canvas::present`, `Backdrop` | shows a drawn surface in a window | transparent, non-activating `NSPanel` (do not ask for Screen Recording only for the blur) |
| `audio.rs`, `mute.rs`, `player.rs` | microphone, muting, playback | Core Audio |
| `sys.rs` | settings, clipboard, paste, start at login | keep the settings shared; `NSPasteboard`, `CGEvent`, `SMAppService` |
| `field.rs`, `edit.rs`, `words_app.rs` | finding and editing text boxes, cursor | Accessibility API, `NSTextField` |
| `folders.rs`, `appicon.rs`, `agents.rs` | folder picker, app icons, agent config paths | `NSOpenPanel`, app bundles, macOS paths |
| `download.rs`, `update.rs` | HTTP, checksums, installing | share the logic, replace WinHTTP and BCrypt |
| `page.rs` | settings window behaviour | move its Windows calls behind the platform layer |
| `lib.rs` | data and model folders | `~/Library/Application Support/Dictagram` |
| `history.rs`, `subs.rs` | local time, word boundaries (ICU) | system time; macOS ships ICU as `libicucore` |
| `build.rs`, `setup/` | icon, manifest, installer | app bundle; `setup/` stays Windows only |

## Structure rules

1. Same repository, same version in `Cargo.toml`. No fork, no copied modules, no second UI in Swift, Tauri or Electron.
2. OS code lives in `src/platform/windows/` and `src/platform/macos/`, behind one interface in `src/platform/mod.rs`. Shared code calls only that interface, and `cfg(target_os)` stays inside `platform/` and `Cargo.toml`.
3. Move the app's behaviour out of `main.rs` into a shared module. It receives events (key down and up, click, file drop, timer) and asks the platform to act. Without this step every new feature has to be written twice.
4. Keep the settings, history and words file formats. Add keys if needed; never change what an existing key means.
5. OS dependencies are target specific and thin (for example the `objc2` crates).
6. As on Windows, nothing leaves the computer: the network is used only for model downloads and the update check.
7. No portable mode inside the app bundle: writing there breaks its signature.

## Order of work, one small pull request each

1. `cargo build --lib --bin dictagram-cli` and `cargo test --lib --bin dictagram-cli` pass on macOS, and a CI workflow builds and tests Windows and macOS on every push and pull request. The draft Android pull request already moves `windows-sys` under `cfg(windows)` and handles `subs.rs`, so please do not redo those two differently. Some tests assume Windows paths, for example `a_folder_inside_a_portable_copy_moves_with_it`, and need fixing.
2. The platform layer, Windows only, with no change in behaviour.
3. Dictation on macOS: microphone, hold-to-talk key, popup, paste.
4. Menu bar, settings window, first-run setup (with the Microphone, Accessibility and Input Monitoring permissions), history, words, file transcription.
5. Packaging and updates.

## Releases must not break Windows updates

Installed copies read `releases/latest` of this repository.

- Every release marked *latest* must contain `Dictagram-Setup.exe` and `Dictagram-Portable.zip`, under exactly these names.
- macOS files go into the same `vX.Y.Z` release under their own names (for example `Dictagram-macOS.dmg`). A macOS-only release must never be marked *latest*.
- The macOS updater checks the SHA-256 of what it downloads, and treats a release without a macOS file yet as "nothing new".
- Aim for a universal build (Apple silicon and Intel). Signing and notarization need an Apple Developer account; the maintainer holds the keys.
- Versions, `assets/whatsnew.txt` and releases are the maintainer's.

## Every pull request

- `cargo build --release` and `cargo test` pass on Windows, and Windows behaves as before.
- macOS passes too: the library and CLI until step 3, everything from then on.
- It is tried on a real Mac: say which chip and macOS version, and add screenshots for anything visible.
- `Dictagram --render <folder>` draws every surface to PNG; compare the two systems.

## License

The app is GPL-3.0-or-later and contributions are accepted under the same license. Keep the existing notices (`assets/telegram/NOTICE.txt`, `engine/LICENSE`).
