<p align="center"><img src="assets/Icon/Dictagram-256.png" width="120" alt="Dictagram icon"></p>
<h1 align="center">Dictagram</h1>
<p align="center"><b>Private, offline voice typing for Windows</b><br>Speech to text on your own PC, built on the recognizer Telegram open-sourced.</p>
<p align="center"><b>English</b> · <a href="docs/README.fa.md">فارسی</a> · <a href="docs/README.tr.md">Türkçe</a> · <a href="docs/README.az.md">Azərbaycanca</a> · <a href="docs/README.ru.md">Русский</a> · <a href="docs/README.ar.md">العربية</a> · <a href="docs/README.zh.md">简体中文</a></p>
<p align="center">
<a href="https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Setup.exe"><img src="https://img.shields.io/badge/Download-Windows_10%2F11-419CFF?style=for-the-badge" alt="Download Dictagram for Windows"></a>
</p>
<p align="center"><img src="assets/screens/dictation.webp" width="780" alt="Dictagram live dictation panel typing English, then mixed Persian and English"></p>

Hold **Right Ctrl**, speak, let go. The text lands where you were typing. Your voice never leaves your computer.

Made for Telegram users, and for anyone who cares about privacy.

## Features

- **Fully offline.** No account, no cloud, no telemetry. The internet is used only to download language models and to check GitHub for updates (you can set updates to Manual).
- **Live text** while you are still speaking, with automatic punctuation and language detection.
- **73 languages**, mostly 30–40 MB per model, downloaded inside the app. Persian + English mixed speech is supported.
- **Works in other apps**: finds the text box and pastes. If there is none, the words are kept and you are told to press Ctrl+V.
- **Transcribe files**: audio and video to `.srt`, `.vtt`, `.txt`, `.lrc` and `.json`. Dictation always goes first.
- **Light**: pure Rust, one small installer, no runtime to install. Models are unloaded when idle.

## Screenshots

| Dictation | Languages |
|---|---|
| <img src="assets/screens/settings.png" alt="Dictation settings"> | <img src="assets/screens/languages.png" alt="Language and model manager"> |

| Transcribe files | Subtitles |
|---|---|
| <img src="assets/screens/files_ready.png" alt="Files waiting to be transcribed"> | <img src="assets/screens/files_done.png" alt="Finished subtitles in many scripts"> |

| History | About and updates |
|---|---|
| <img src="assets/screens/history.png" alt="Dictation history"> | <img src="assets/screens/about.png" alt="About page"> |

## Install

1. Download [`Dictagram-Setup.exe`](https://github.com/Evilenor/Dictagram/releases/latest/download/Dictagram-Setup.exe) and run it.
2. Windows may show a SmartScreen warning because the installer is not code-signed. Choose **More info → Run anyway**.
3. Open **Languages** and download yours. For English with Persian, take **English + Persian** and **English, Russian, Ukrainian** (the stronger English model).

## How to use

| Do this | To |
|---|---|
| Hold Right Ctrl | talk, release to paste |
| Tap Right Ctrl twice | keep listening hands-free |
| Ctrl + Shift + Space | start and finish |

The talk key and the shortcut can be changed in settings. Accuracy depends on the language, your microphone and the noise around you; names and rare words can come out wrong.

## Build from source

```
cargo build --release
cargo build --release --manifest-path setup\Cargo.toml
```

`tools\dist.ps1` builds both and leaves the installer in `dist\`.

## Credits

The speech recognition is Telegram's work: the [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) and the [tinyasr](https://github.com/dkaraush/tinyasr) engine (commit `39021c5`, in `engine/`). Dictagram turns them into a Windows app. Icons and fonts come from [Telegram for Android](https://github.com/DrKLO/Telegram) (see `assets/telegram/NOTICE.txt`), speech detection is [Silero VAD](https://github.com/snakers4/silero-vad) (MIT), and the sound dots follow the layout of TelegramMessenger/Dictator (MIT, © 2026 Telegram Messenger LLP).

**An independent project, not affiliated with or endorsed by Telegram.**

## Support

Dictagram is free and open source. A [donation](https://the-evilenor.vercel.app/support) or a ⭐ helps it grow.

[Website](https://the-evilenor.vercel.app) · [GitHub](https://github.com/Evilenor) · [X](https://x.com/evilenor0) · [Telegram](https://t.me/TheEvilenor)

## License

[GPL-3.0-or-later](LICENSE)
