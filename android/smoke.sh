#!/usr/bin/env bash
# Installs the APK on an emulator, opens the settings page and the keyboard, and fails on any crash.
set -euo pipefail
P=io.github.evilenor.dictagram
mkdir -p shots
adb install -r apk/emulator-x86_64.apk
adb logcat -c
# Android 14 takes a moment to list a freshly installed keyboard
for _ in $(seq 30); do adb shell ime enable $P/.DictagramIme && break; sleep 2; done
adb shell ime set $P/.DictagramIme
adb shell am start -W -n $P/.SettingsActivity
sleep 10
# hide the keyboard and go to the top: the dictation panel drawn by the Rust code is there
adb shell input keyevent KEYCODE_BACK
sleep 2
for _ in 1 2 3; do adb shell input swipe 160 150 160 600 100; sleep 1; done
adb exec-out screencap -p > shots/settings.png
for _ in $(seq 8); do adb shell input swipe 160 550 160 80 100; sleep 1; done
adb exec-out screencap -p > shots/updates.png
adb shell dumpsys jobscheduler | grep UpdateJob > /dev/null
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb exec-out screencap -p > shots/keyboard.png
adb logcat -d > shots/logcat.txt
if grep -E "FATAL EXCEPTION|Fatal signal|UnsatisfiedLinkError" shots/logcat.txt; then exit 1; fi
adb shell "pidof $P || ps | grep $P"
