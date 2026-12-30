#!/usr/bin/env bash
# Installs the APK on an emulator, opens the settings page and the keyboard, and fails on any crash.
set -euo pipefail
P=io.github.evilenor.dictagram
mkdir -p shots
adb install -r apk/app-x86_64-release.apk
adb logcat -c
adb shell ime enable $P/.DictagramIme
adb shell ime set $P/.DictagramIme
adb shell am start -W -n $P/.SettingsActivity
sleep 10
adb exec-out screencap -p > shots/settings.png
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb exec-out screencap -p > shots/keyboard.png
adb logcat -d > shots/logcat.txt
if grep -E "FATAL EXCEPTION|Fatal signal|UnsatisfiedLinkError" shots/logcat.txt; then exit 1; fi
adb shell "pidof $P || ps | grep $P"
