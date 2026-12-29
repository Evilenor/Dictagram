<p align="center"><img src="assets/Icon/Dictagram-256.png" width="112" alt="Dictagram icon"></p>

# Dictagram

Offline dictation for Windows. Hold **Right Ctrl**, speak, let go, and the text lands where your cursor was.
Tap it twice to keep listening hands-free, or start and stop with **Ctrl+Shift+Space**.
Made for Telegram users who care about privacy: your voice and text never leave the PC. The internet is only used to
download language models and to ask GitHub for a new version (set updates to Manual on the About page to stop that).

It runs on [tinyasr](https://github.com/dkaraush/tinyasr), the small speech recognizer Telegram open-sourced,
with a panel inspired by Telegram's voice dictation. An independent project, **not affiliated with Telegram**.

- Live text while you speak, automatic language detection, mixed Persian + English
- Auto-paste, optional auto-send with Enter
- Audio and video files to text and subtitles (`.srt`, `.vtt`, `.txt`, `.lrc`, `.json`)
- 75 languages, about 30-40 MB each, downloaded from inside the app
- Pure Rust, no runtime to install

## Start

Download `Dictagram-Setup.exe` from [Releases](../../releases) and run it. It installs to
`Program Files\The Evilenor\Dictagram`; remove it from Windows' Apps list (your models and settings stay).
Then download a language on the settings page.
For English and Persian take **English, Persian** and **English, Russian, Ukrainian** (the stronger English model).

## فارسی

دیکته‌ی کاملاً آفلاین برای ویندوز. کلید `Right Ctrl` را نگه دارید، حرف بزنید و رها کنید تا متن همان‌جایی که مکان‌نماست نوشته شود. برای حالت هندزفری دو بار پشت سر هم بزنید (یا با `Ctrl+Shift+Space` شروع و تمام کنید).
صدای شما از کامپیوتر خارج نمی‌شود. تشخیص گفتار با موتور متن‌باز tinyasr از تلگرام انجام می‌شود. این پروژه مستقل است و وابسته به تلگرام نیست.

## Build

```
cargo build --release                               # target\release\Dictagram.exe
cargo build --release --manifest-path setup\Cargo.toml # setup\target\release\Dictagram-Setup.exe
```

`tools\dist.ps1` does both and leaves the installer in `dist\`. Tests are the scripts in `tools\`, run through
`tools\uitest-run.ps1` on a desktop nobody sees.

## Releasing

Raise `version` in `Cargo.toml`, run `tools\dist.ps1`, then publish a GitHub release tagged `vX.Y.Z` with
`dist\Dictagram-Setup.exe` attached. Installed copies find it, check its SHA-256 and offer to install it.

## Credits

The speech recognition is Telegram's work: the [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR)
and what they can do are theirs. Dictagram only puts them into a Windows app. Icons and type come from
[Telegram for Android](https://github.com/DrKLO/Telegram) (see `assets/telegram/NOTICE.txt`), and speech
detection is [Silero VAD](https://github.com/snakers4/silero-vad) (MIT).

## Support

Dictagram is free. [Donations](https://the-evilenor.vercel.app/support) keep it improving.

## Icon

A send dart leaving a text cursor, on Telegram's blue. `src/mark.rs` draws it, and
`cargo run --release --example icon` writes the files in `assets/Icon`.

## License

GPL-3.0-or-later. The recognizer in `engine/` is from [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
(commit `39021c5`, GPL-3.0); it is built here as a Rust library only.

The layout of the sound dots follows TelegramMessenger/Dictator (MIT, Copyright (c) 2026 Telegram Messenger LLP).
