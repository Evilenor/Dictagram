#!/usr/bin/env bash
# Installs the APK on an emulator, opens the settings page and the keyboard, and fails on any crash.
set -euo pipefail
P=io.github.evilenor.dictagram
mkdir -p shots
# the screen of the phone the keyboard was measured on (Galaxy A20)
adb shell wm size 720x1560
adb shell wm density 280
adb install -r apk/emulator-x86_64.apk
adb logcat -c
# Android 14 takes a moment to list a freshly installed keyboard
for _ in $(seq 30); do adb shell ime enable $P/.DictagramIme && break; sleep 2; done
adb shell ime set $P/.DictagramIme
adb shell am start -W -n $P/.SettingsActivity
sleep 10
# the page opens at the top: the dictation panel drawn by the Rust code is there
adb exec-out screencap -p > shots/settings.png
adb shell input swipe 360 1300 360 500 300; sleep 2
adb exec-out screencap -p > shots/settings-cards.png
for _ in $(seq 8); do adb shell input swipe 360 1300 360 250 100; sleep 1; done
adb exec-out screencap -p > shots/updates.png
adb shell dumpsys jobscheduler | grep UpdateJob > /dev/null
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb exec-out screencap -p > shots/keyboard.png
# the keyboard says where it is; the taps below are in dp from its top edge (280 dpi = 1.75 px)
top=$(adb logcat -d | grep -o 'keys top=[0-9]*' | tail -1 | cut -d= -f2)
row() { echo $((top + (42 + 52 * ($1 - 1) + 26) * 175 / 100)); }
shot() { sleep 2; adb exec-out screencap -p > shots/$1.png; }
adb shell input swipe 250 $(row 4) 520 $(row 4) 150; shot persian
adb shell input swipe 180 $(row 2) 180 $(row 2) 1500 &
sleep 1; adb exec-out screencap -p > shots/longpress.png; wait
# holding the space bar turns it into a trackpad: the letters fade
adb shell input swipe 360 $(row 4) 360 $(row 4) 1500 &
sleep 1; adb exec-out screencap -p > shots/trackpad.png; wait
adb shell input tap 36 $(row 4); shot symbols
adb shell input tap 36 $(row 4); adb shell input tap 108 $(row 4); shot emoji
adb logcat -d > shots/logcat.txt
# SSLHandshakeException: an old Android that cannot reach GitHub (see App.kt)
if grep -E "FATAL EXCEPTION|Fatal signal|UnsatisfiedLinkError|SSLHandshakeException|extra root certificate" shots/logcat.txt; then exit 1; fi
adb shell "pidof $P || ps | grep $P"
