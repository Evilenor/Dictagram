#!/usr/bin/env bash
# Installs the APK on an emulator, opens the settings page and the keyboard, and fails on any crash.
set -euo pipefail
P=io.github.evilenor.dictagram
mkdir -p shots
# The screen of the phone the keyboard was measured on (Galaxy A20) is built into the emulator by the workflow:
# `wm size` at run time never reached Android 6, and the taps below then missed its 320x640 screen.
adb shell wm size; adb shell wm density
[[ $(adb shell wm size) == *720x1560* && $(adb shell wm density) == *280* ]] || { echo "the emulator does not have the A20's screen"; exit 1; }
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
# is this on the screen now?
has() {
  # the dump is sometimes refused while a view is still moving (Android 6): ask again
  for _ in 1 2 3 4 5; do
    adb shell rm -f /sdcard/ui.xml
    adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
    if adb shell cat /sdcard/ui.xml | grep -q "$1"; then return 0; fi
    sleep 2
  done
  return 1
}
# taps the section bar's item of that name (its description), found in the screen's own tree
tap() {
  adb shell rm -f /sdcard/ui.xml
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
  local box
  box=$(adb shell cat /sdcard/ui.xml | tr -d '\r' | sed 's/></>\n</g' | grep "content-desc=\"$1\"" | head -1 \
    | grep -o 'bounds="[^"]*"' | grep -o '[0-9]\+' | tr '\n' ' ') || return 1
  [[ -n $box ]] || return 1
  set -- $box
  adb shell input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 ))
}
# every section of the window, one after the other; the last is About, where the updates are
for section in Keyboard Transcribe Languages History About; do
  tap "$section" || { echo "the $section section is not in the bar"; exit 1; }
  sleep 2
  adb exec-out screencap -p > shots/section-$section.png
done
has "Update automatically" || { echo "the About section did not open"; adb shell cat /sdcard/ui.xml > shots/ui-fail.xml; exit 1; }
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
# translation, end to end: the packs go where a download would put them, then the toolbar key translates
packs=https://raw.githubusercontent.com/dkaraush/tinytranslate/7a5531ca12c0712394664dd7dc9f94d888c9a6c5/models
adb root; adb wait-for-device; sleep 3
for n in core en en_in fa fa_out; do
  curl -fsSL --retry 3 $packs/$n.ttpack.gz | gunzip > $n.ttpack
  adb push $n.ttpack /data/local/tmp/ > /dev/null
done
to=/data/data/$P/files/models/translate
owner=$(adb shell stat -c %u:%g /data/data/$P | tr -d '\r')
adb shell "mkdir -p $to && cp /data/local/tmp/*.ttpack $to/ && chown -R $owner /data/data/$P/files && restorecon -R /data/data/$P/files"
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb shell input text hello%smy%sfriend
sleep 2
# the third key of the toolbar's six
adb shell input tap 300 $((top + 21 * 175 / 100))
sleep 30; adb exec-out screencap -p > shots/translated.png
has "سلام" || { echo "the typed text was not translated"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
adb logcat -d > shots/logcat.txt
# SSLHandshakeException: an old Android that cannot reach GitHub (see App.kt)
if grep -E "FATAL EXCEPTION|Fatal signal|UnsatisfiedLinkError|SSLHandshakeException|extra root certificate" shots/logcat.txt; then exit 1; fi
adb shell "pidof $P || ps | grep $P"
