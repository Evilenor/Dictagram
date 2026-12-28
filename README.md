<p align="center"><img src="assets/Icon/Main.png" width="112" alt="Dictagram icon"></p>

# Dictagram

Offline dictation for Windows. Hold **Right Ctrl**, speak, let go, and the text lands where your cursor was.
Tap it twice to keep listening hands-free, or start and stop with **Ctrl+Shift+Space**.
Your voice never leaves the PC; the internet is only used to download language models.

It runs on [tinyasr](https://github.com/dkaraush/tinyasr), the small speech recognizer Telegram open-sourced,
with a panel inspired by Telegram's voice dictation. An independent project, **not affiliated with Telegram**.

- Live text while you speak, automatic language detection, mixed Persian + English
- Auto-paste, optional auto-send with Enter
- Audio files to text, subtitles (`.srt`) and timed lyrics (`.lrc`)
- 75 languages, about 30-40 MB each, downloaded from inside the app
- Pure Rust, no runtime to install

## Start

Download `Dictagram.exe` from [Releases](../../releases), run it, and download a language on the settings page.
For English and Persian take **English, Persian** and **English, Russian, Ukrainian** (the stronger English model).

## فارسی

دیکته‌ی کاملاً آفلاین برای ویندوز. کلید `Right Ctrl` را نگه دارید، حرف بزنید و رها کنید تا متن همان‌جایی که مکان‌نماست نوشته شود. برای حالت هندزفری دو بار پشت سر هم بزنید (یا با `Ctrl+Shift+Space` شروع و تمام کنید).
صدای شما از کامپیوتر خارج نمی‌شود. تشخیص گفتار با موتور متن‌باز tinyasr از تلگرام انجام می‌شود. این پروژه مستقل است و وابسته به تلگرام نیست.

## Icon

A send dart leaving a text cursor, on Telegram's blue. `src/mark.rs` draws it, and
`cargo run --release --example icon` writes the files in `assets/Icon`.

## License

GPL-3.0-or-later. The recognizer in `engine/` is from [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr)
(commit `39021c5`, GPL-3.0); it is built here as a Rust library only.

The settings styling follows TelegramMessenger/Dictator (MIT, Copyright (c) 2026 Telegram Messenger LLP).
