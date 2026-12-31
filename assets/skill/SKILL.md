---
name: dictagram
description: Transcribe audio or video and make subtitles (SRT, VTT, TXT, LRC, JSON) on this Windows PC with Dictagram, fully offline. Use it to transcribe a recording, subtitle a video, or turn speech in a file into text.
---

# Dictagram

Speech to text that runs on this PC. Nothing is uploaded.

If you have the `dictagram` MCP tools (`transcribe`, `make_subtitles`, `list_languages`), use them and skip the command line below.

## Command line

Program: `{CLI}`
In PowerShell put `&` before the quoted path. Quote every file path.

## Commands

| Command | Does |
|---|---|
| `transcribe <files...>` | prints what is said |
| `subtitles <files...>` | writes subtitle files beside each file and prints their paths |
| `languages` | lists the installed languages |
| `help` | all options |

## Options

| Option | Meaning |
|---|---|
| `--lang fa` | the file is in this language only |
| `--only "fa,en"` | the file mixes these languages |
| `--format "srt,vtt,txt,lrc,json"` | which files to write (default `srt`) |
| `--style standard\|short\|words` | one line per subtitle, shorter lines, or one word each |
| `--out-dir <folder>` | write the files there |
| `--json` | one JSON object on stdout, for reading in code |

## Examples

```
& "{CLI}" languages --json
& "{CLI}" subtitles "C:\Videos\talk.mp4" --format "srt,vtt" --json
& "{CLI}" transcribe "C:\Audio\note.m4a" --lang en
```

`--json` output:

```
{"files":[{"file":"C:\\Videos\\talk.mp4","ok":true,"language":"en","text":"...","written":["C:\\Videos\\talk.srt"]}]}
```

A failed file has `"ok":false` and `"error"`. Exit code: 0 all done, 1 something failed, 2 wrong usage.

## Good to know

- Only installed languages work. If `--lang` names another, ask the user to download it in Dictagram, **Languages**.
- When the user says which language is spoken, pass `--lang`; it is more reliable than detection.
- Existing files are never overwritten: a second run writes `talk.dictagram.srt`. Report the paths the command printed.
- Subtitles are in the language spoken. Dictagram does not translate.
- WAV, MP3, M4A, FLAC, OGG and most MP4/MKV files are read directly. Opus voice notes and some video files need ffmpeg installed.
- Recognition can get names and rare words wrong. If accuracy matters, read the result through and tell the user what looks doubtful.
