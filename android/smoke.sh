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
# whatever stops the test, the log says why
trap 'adb logcat -d > shots/logcat-exit.txt 2>/dev/null || true; grep -A30 "FATAL EXCEPTION" shots/logcat-exit.txt | head -45 || true' EXIT
# Android 14 takes a moment to list a freshly installed keyboard
for _ in $(seq 30); do adb shell ime enable $P/.DictagramIme && break; sleep 2; done
adb shell ime set $P/.DictagramIme
adb shell am start -W -n $P/.SettingsActivity --es page dictation
sleep 10
# the page opens at the top: the dictation panel drawn by the Rust code is there
adb exec-out screencap -p > shots/settings.png
adb shell input swipe 360 1300 360 500 300; sleep 2
adb exec-out screencap -p > shots/settings-cards.png
# is it on the screen right now (one look, no waiting)?
look() {
  adb shell rm -f /sdcard/ui.xml
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
  adb shell cat /sdcard/ui.xml | grep -q "$1"
}
# is this on the screen now?
has() {
  # the dump is sometimes refused while a view is still moving (Android 6): ask again
  for _ in 1 2 3 4 5; do
    if look "$1"; then return 0; fi
    sleep 2
  done
  return 1
}
# taps the item of that name: a section of the bar (its description) or a button (its text), found in the screen's own tree
tap() {
  adb shell rm -f /sdcard/ui.xml
  adb shell uiautomator dump /sdcard/ui.xml > /dev/null 2>&1
  local box
  box=$(adb shell cat /sdcard/ui.xml | tr -d '\r' | sed 's/></>\n</g' | grep "\(content-desc\|text\)=\"$1\"" | head -1 \
    | grep -o 'bounds="[^"]*"' | grep -o '[0-9]\+' | tr '\n' ' ') || return 1
  [[ -n $box ]] || return 1
  set -- $box
  adb shell input tap $(( ($1 + $3) / 2 )) $(( ($2 + $4) / 2 ))
}
# a plain first launch shows the setup
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity
sleep 5
adb exec-out screencap -p > shots/wizard.png
# the setup in Persian, right to left, and back
tap "فارسی" || { echo "the setup offers no Persian"; exit 1; }
sleep 3
adb exec-out screencap -p > shots/wizard-fa.png
has "رد کردن راه‌اندازی" || { echo "the setup did not turn Persian"; adb shell cat /sdcard/ui.xml > shots/ui-fail.xml; exit 1; }
tap "English" || { echo "no way back to English from Persian"; exit 1; }
sleep 3
tap "Skip setup" || { echo "the first run shows no setup"; exit 1; }
sleep 2
# every section of the window, one after the other; the last is About, where the updates are
for section in Keyboard Translate Transcribe Models History About; do
  tap "$section" || { echo "the $section section is not in the bar"; exit 1; }
  sleep 2
  adb exec-out screencap -p > shots/section-$section.png
done
has "Update automatically" || { echo "the About section did not open"; adb shell cat /sdcard/ui.xml > shots/ui-fail.xml; exit 1; }
adb shell dumpsys jobscheduler | grep UpdateJob > /dev/null
# a new installation types the phone's own languages: the emulator is English, so another one is added the way a
# person adds it, by searching for it among all of them
language() {
  adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page keyboard
  sleep 4
  tap "Search languages" || { echo "the languages cannot be searched"; exit 1; }
  sleep 2
  adb shell input text "$1"
  sleep 2
  tap "$2" || { echo "$1 is not offered as a keyboard language"; adb exec-out screencap -p > shots/ui-fail.png; exit 1; }
  sleep 1
}
language Persian "فارسی"
adb exec-out screencap -p > shots/languages-search.png
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb exec-out screencap -p > shots/keyboard.png
# what a screen reader finds on the drawn keys; only a newer uiautomator lists the keyboard's window, so this reports
# and does not fail
adb shell rm -f /sdcard/windows.xml
adb shell uiautomator dump --windows /sdcard/windows.xml > /dev/null 2>&1 || true
found=$(adb shell cat /sdcard/windows.xml 2>/dev/null | grep -o 'content-desc="\(q\|Delete\|Space, [^"]*\|Dictate\)"' | sort -u | tr '\n' ' ' || true)
echo "screen reader finds: ${found:-nothing listed}"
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
# a hand held down offers its skin tones (Android 6 has none to offer): the people tab, then its first emoji
adb shell input tap 200 $((top + 21 * 175 / 100)); sleep 1
adb shell input swipe 45 $((top + 66 * 175 / 100)) 45 $((top + 66 * 175 / 100)) 900; shot skin
[[ $(adb shell getprop ro.build.version.sdk | tr -d '\r') -lt 24 ]] || adb logcat -d | grep 'tones offered' || { echo "no skin tones were offered"; exit 1; }
# translation, end to end: the packs go where a download would put them, then the toolbar key translates
packs=https://raw.githubusercontent.com/dkaraush/tinytranslate/7a5531ca12c0712394664dd7dc9f94d888c9a6c5/models
for _ in 1 2 3 4 5; do adb root && break; sleep 3; done   # adbd sometimes closes the connection as it restarts
adb wait-for-device; sleep 3
for n in core en en_in en_out fa fa_in fa_out; do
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
# the translation page: both languages show as downloaded, and choosing one says it is ready
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page languages --ei tab 1
sleep 5; adb exec-out screencap -p > shots/translation-languages.png
has "Downloaded" || { echo "the downloaded translations are not marked so"; exit 1; }
tap "Persian" || { echo "Persian is not offered as a target"; exit 1; }
shot translation-ready
has "Translates both ways" || { echo "the chosen translation does not say it is ready"; exit 1; }
tap "Off"   # the dictation further down is not to be translated
# translating the screen, end to end: the service is turned on, and the translate key with nothing typed reads the
# page behind the keyboard. Told by the log: asking for the screen's tree would unbind the service meanwhile
if [[ $(adb shell getprop ro.build.version.sdk | tr -d '\r') -ge 22 ]]; then
  adb shell settings put secure enabled_accessibility_services $P/$P.ScreenReader
  adb shell settings put secure accessibility_enabled 1
  adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
  sleep 10
  adb shell input tap 300 $((top + 21 * 175 / 100))
  sleep 30; adb exec-out screencap -p > shots/screen-translated.png
  adb logcat -d | grep 'screen: [1-9][0-9]* translated' || { echo "the screen was not translated"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -30; exit 1; }
  adb shell settings put secure accessibility_enabled 0
  adb shell settings delete secure enabled_accessibility_services
fi
# word suggestions, end to end: the list goes where a download would put it, and the word offered in the middle is tapped
lists=https://raw.githubusercontent.com/hermitdave/FrequencyWords/525f9b560de45753a5ea01069454e72e9aa541c6/content/2018
curl -fsSL --retry 3 $lists/en/en_50k.txt -o en.txt
adb push en.txt /data/local/tmp/ > /dev/null
dicts=/data/data/$P/files/dictionaries
adb shell "mkdir -p $dicts && cp /data/local/tmp/en.txt $dicts/ && chown -R $owner /data/data/$P/files && restorecon -R /data/data/$P/files"
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
# the keyboard was left on Persian: back to English
adb shell input swipe 250 $(row 4) 520 $(row 4) 150; sleep 1
adb shell input text hel
sleep 5; adb exec-out screencap -p > shots/suggestions.png
adb shell input tap 352 $((top + 21 * 175 / 100))
sleep 2; adb exec-out screencap -p > shots/suggestion-picked.png
has 'text="he[a-z]* "' || { echo "the offered word did not reach the field"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
adb logcat -d | grep 'dictionary en:' || true
# swipe typing, end to end: one straight stroke from t to o writes "to"
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb shell input swipe 324 $(row 1) 612 $(row 1) 400
sleep 3; adb exec-out screencap -p > shots/swiped.png
has 'text="[Tt]o "' || { echo "the swiped word did not reach the field"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
adb logcat -d | grep 'swipe:' || true
# emoji, end to end: the English names go where a download would put them. A typed word is offered its emoji above
# the keys (seen in the screenshot); "dog" typed into the emoji search finds the dog, and a tap writes it
adb push android/emoji-words/en /data/local/tmp/emoji-en > /dev/null
emoji=/data/data/$P/files/emoji
adb shell "mkdir -p $emoji && cp /data/local/tmp/emoji-en $emoji/en && chown -R $owner /data/data/$P/files && restorecon -R /data/data/$P/files"
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb shell input text dog
sleep 4; adb exec-out screencap -p > shots/emoji-offered.png
# where a key of the panel or of the search stands, as the keyboard itself says
at() { adb logcat -d | grep -o "$1 [0-9]* [0-9]*" | tail -1 | grep -o '[0-9]* [0-9]*$'; }
adb shell input tap 108 $(row 4); sleep 3; adb exec-out screencap -p > shots/emoji-panel.png
adb shell input tap $(at 'emoji search key at'); sleep 2
adb exec-out screencap -p > shots/emoji-search.png
# d, o, g
adb shell input tap 216 $(row 2); adb shell input tap 612 $(row 1); adb shell input tap 360 $(row 2)
sleep 3; adb exec-out screencap -p > shots/emoji-searched.png
adb shell input tap $(at 'first at'); sleep 2
adb exec-out screencap -p > shots/emoji-found.png
adb logcat -d | grep 'emoji search: picked' || { echo "no emoji was found and written"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
# one-handed typing, end to end: the toolbar's first key moves the keys to the right and they type there; the two
# buttons beside them then move them to the left and back to the full width
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb shell input tap 60 $((top + 21 * 175 / 100))
sleep 1; adb exec-out screencap -p > shots/onehand-right.png
adb shell input tap 159 $(row 1)   # q, where the ten keys now take the right 590 of 720 px
sleep 2
has 'text="[Qq]"' || { echo "a key did not type where it was moved to"; exit 1; }
# in the free strip, 130 px wide: the other side at a third of the keys' height, full width at two thirds
adb shell input tap 65 $((top + 126 * 175 / 100))
sleep 1; adb exec-out screencap -p > shots/onehand-left.png
adb shell input tap 655 $((top + 210 * 175 / 100))
sleep 1
adb shell input tap 36 $(row 1)
sleep 2; adb exec-out screencap -p > shots/onehand-off.png
has 'text="[Qq]q"' || { echo "the keys did not come back to the full width"; exit 1; }
# floating: holding the one-handed button lifts the keys off the bottom, narrower. They type where they now are, the
# handle under them moves them, and the sign at the handle's end puts them back
floating() { adb logcat -d | grep -o 'floating left=[0-9]* top=[0-9]* wide=[0-9]* high=[0-9]*' | tail -1; }
part() { echo "$1" | grep -o "$2=[0-9]*" | cut -d= -f2; }
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb shell input swipe 60 $((top + 21 * 175 / 100)) 60 $((top + 21 * 175 / 100)) 900
sleep 3; adb exec-out screencap -p > shots/floating.png
stood=$(floating) || true
[[ -n $stood ]] || { echo "holding the one-handed button did not float the keyboard"; exit 1; }
l=$(part "$stood" left); t=$(part "$stood" top); w=$(part "$stood" wide); h=$(part "$stood" high)
[[ $w -lt 720 ]] || { echo "the floating keyboard is as wide as the screen"; exit 1; }
# q: the first of ten keys in the first letter row, whose middle is 42 + 24 dp down the keyboard
adb shell input tap $((l + w / 20)) $((t + 66 * 175 / 100))
sleep 2
has 'text="[Qq]"' || { echo "a key did not type on the floating keyboard"; exit 1; }
hold=$((t + h + 16 * 175 / 100))
adb shell input swipe $((l + w / 2)) $hold $((l + w / 2 - 40)) $((hold - 300)) 600
sleep 3; adb exec-out screencap -p > shots/floating-moved.png
moved=$(floating)
l=$(part "$moved" left); up=$(part "$moved" top)
[[ $up -lt $((t - 200)) ]] || { echo "the handle did not move the keyboard: $stood then $moved"; exit 1; }
adb shell input tap $((l + w - 26 * 175 / 100)) $((up + h + 16 * 175 / 100))
sleep 3; adb exec-out screencap -p > shots/floating-docked.png
adb shell input tap 36 $(row 1)
sleep 2
has 'text="[Qq]q"' || { echo "the handle's end did not dock the keyboard"; exit 1; }
# file transcription, end to end: the speech models and a clip go where the app keeps its own files, then the
# clip is shared to the app like any recording would be, and Start is pressed
src=https://raw.githubusercontent.com/dkaraush/tinyasr/39021c5372df3d311c9968583c60331e03ab097b/models
for n in silero_vad.onnx tinylid.bin tinypar.tpar fa.tzf; do
  curl -fsSL --retry 3 $src/$n.gz | gunzip > $n
  adb push $n /data/local/tmp/ > /dev/null
done
adb push clips/clip.mp3 /data/local/tmp/ > /dev/null
adb shell "mkdir -p /data/data/$P/files/models && cd /data/local/tmp && cp silero_vad.onnx tinylid.bin tinypar.tpar fa.tzf /data/data/$P/files/models/ && cp clip.mp3 /data/data/$P/files/ && chown -R $owner /data/data/$P/files && restorecon -R /data/data/$P/files"
adb logcat -d > shots/logcat-before.txt
adb logcat -c
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity -a android.intent.action.SEND -t audio/mpeg --eu android.intent.extra.STREAM file:///data/data/$P/files/clip.mp3
sleep 6
adb exec-out screencap -p > shots/file-chosen.png
tap "Start" || { echo "the Files page did not offer Start"; exit 1; }
finished=0
for _ in $(seq 40); do
  # Android 13 and later ask for notifications when the work starts: answer it like a person would
  # the button reads "ALLOW" on the emulator's Android 14 and "Allow" elsewhere
  # (the dialog may still be moving and refuse the dump: an unanswered tap must not end the test, the next round asks again)
  if look "send you notifications"; then tap "[Aa][Ll][Ll][Oo][Ww]" || true; sleep 2; continue; fi
  if look "Save as"; then finished=1; break; fi
  if look "could not be read\|No speech\|Download a language\|did not let"; then break; fi
  sleep 4
done
adb exec-out screencap -p > shots/file-transcribed.png
adb logcat -d > shots/logcat.txt
adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -15
[[ $finished == 1 ]] || { echo "the file was not transcribed"; exit 1; }
words=$(adb logcat -d | grep -o 'transcribed [0-9]* words' | tail -1 | grep -o '[0-9]\+')
[[ ${words:-0} -ge 5 ]] || { echo "too few words came out of the clip: ${words:-none}"; exit 1; }
# a line of the subtitles is fixed by hand: opened from the list under the file, typed into, kept
for _ in $(seq 8); do
  if look 'text="0:0[0-9]"'; then break; fi
  adb shell input swipe 360 1200 360 600 300; sleep 2
done
tap "0:0[0-9]" || { echo "no subtitle lines under the file"; exit 1; }
sleep 4
adb shell input text zzfixed
sleep 2
adb exec-out screencap -p > shots/subtitle-fix.png
tap "[Kk][Ee][Ee][Pp]" || { echo "the line did not open for fixing"; exit 1; }
sleep 3
has "zzfixed" || { echo "the fixed line is not in the list"; exit 1; }
adb exec-out screencap -p > shots/subtitle-fixed.png
# Android closes apps to free memory: what was read, and the fix made to it, must still be there afterwards
# (the loop ends with true: from Android 7 adb hands back its last status, and a process that is not ours is not an error)
pid() { adb shell "for p in /proc/[0-9]*; do grep -q '^$P' \$p/cmdline 2>/dev/null && echo \${p#/proc/}; done; true" | tr -d '\r' | head -1; }
was=$(pid)
[[ -n $was ]] || { echo "the app's process was not found"; exit 1; }
adb shell kill -9 $was
sleep 4
[[ $(pid) != "$was" ]] || { echo "the app was not closed"; exit 1; }
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page transcribe
sleep 5
has "zzfixed" || { echo "the transcript was lost when the app was closed"; exit 1; }
adb exec-out screencap -p > shots/transcript-kept.png
# back to the top of the page, where the copy button is
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page transcribe
sleep 5
# clipboard history, end to end: the text just transcribed is copied, offered above the keys, then found in the history
tap "[Cc]opy text" || { echo "the Files page did not offer to copy the text"; exit 1; }
sleep 8   # Android 13 and later show a preview of the copy over the keys for a moment
field='text="[^"]\{40,\}"[^>]*class="android.widget.EditText"'
bar=$((top + 21 * 175 / 100))
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
adb exec-out screencap -p > shots/clip-offered.png
adb shell input tap 360 $bar
sleep 2; adb exec-out screencap -p > shots/clip-offered-pasted.png
has "$field" || { echo "the offered copy did not reach the field"; exit 1; }
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
# the second key of the toolbar's six, then the pin of the first tile under the panel's 42 dp head, then the tile
adb shell input tap 180 $bar
shot clips
adb shell input tap 317 $((top + 148 * 175 / 100)); shot clips-pinned
adb shell input tap 180 $((top + 80 * 175 / 100))
sleep 2; adb exec-out screencap -p > shots/clips-pasted.png
has "$field" || { echo "the copy from the history did not reach the field"; exit 1; }
adb logcat -d > shots/logcat-clips.txt
# what cannot be done is said over the keys, with the button that puts it right: here, no microphone yet
adb shell input tap 420 $bar
sleep 2; adb exec-out screencap -p > shots/notice.png
adb logcat -d > shots/logcat-notice.txt
grep -q "notice: bad=true button=true" shots/logcat-notice.txt || { echo "nothing said that the microphone is missing"; exit 1; }
# dictation: the popup floats above the keys, which stay as they are
adb shell pm grant $P android.permission.RECORD_AUDIO
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
# the popup floats: the app behind it must neither move nor resize. A band of the app, under the status bar and well
# above the popup, is compared pixel for pixel from raw screenshots (a few bytes of header, then four a pixel)
band() {
  adb exec-out screencap > shots/screen.raw
  local head=$(( $(stat -c %s shots/screen.raw) - 720 * 1560 * 4 ))
  dd if=shots/screen.raw of="$1" iflag=skip_bytes,count_bytes skip=$(( head + 80 * 720 * 4 )) count=$(( 500 * 720 * 4 )) status=none
  rm shots/screen.raw
}
adb exec-out screencap -p > shots/popup-before.png
band shots/band-before.raw
# the fourth key of the toolbar's six
adb shell input tap 420 $bar
sleep 3; adb exec-out screencap -p > shots/popup.png
band shots/band-popup.raw
moved=$({ cmp -l shots/band-before.raw shots/band-popup.raw || true; } | wc -l)
rm shots/band-*.raw
echo "bytes of the app that changed behind the popup: $moved"
(( moved < 20000 )) || { echo "the app behind the popup moved"; exit 1; }
# Cancel, at the left end of the popup's bar: 29 dp across, and 34 dp above the keys
adb shell input tap 51 $((top - 60))
shot popup-closed
adb logcat -d > shots/logcat-popup.txt
# other scripts: each has its own keys, and Korean letters build syllables
language Hindi "हिन्दी"
language Korean "한국어"
language Thai "ไทย"
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
next() { adb shell input swipe 250 $(row 4) 520 $(row 4) 150; sleep 2; }
# Thai has a row more than the others, so its space bar is one row lower: it is the last one visited
next; next; shot hindi   # from English: Persian, then Hindi
next; shot korean
# h a n: the three letters become one syllable
adb shell input tap 360 $(row 2); adb shell input tap 576 $(row 2); adb shell input tap 144 $(row 2)
sleep 2
adb exec-out screencap -p > shots/korean-typed.png
has 'text="한"' || { echo "the Korean letters did not join"; exit 1; }
next; shot thai
adb logcat -d > shots/logcat-scripts.txt
# History with its recording, end to end: a dictation and its sound go where the app keeps them; its card is opened,
# the sound played, and written out again (the speech models are there from the file test). Last, because stopping the
# app to make it read the new list also takes the keyboard away
# a pinned text's shortcut, end to end: typing it offers the text above the keys, a tap writes it in its place, and
# the Pinned page lists it
adb shell am force-stop $P
printf '{"t":1,"x":"12 Rose Street","p":true,"i":false,"s":"adr"}\n' > clips.jsonl
adb push clips.jsonl /data/local/tmp/ > /dev/null
adb shell "cp /data/local/tmp/clips.jsonl /data/data/$P/files/ && chown -R $owner /data/data/$P/files && restorecon -R /data/data/$P/files"
adb logcat -c
# stopping the app gives the phone its own keyboard back
adb shell ime enable $P/.DictagramIme
adb shell ime set $P/.DictagramIme
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --ez try true
sleep 8
# the keyboard was left on Thai, whose extra row puts the offer higher: one more step is back to English
next
# the page can open short of the field, which the screen then neither shows nor reports: go to its end and tap it
adb shell input swipe 360 850 360 250 200; adb shell input swipe 360 850 360 250 200; sleep 2
adb shell input tap 360 $((top - 90)); sleep 1
adb shell input text adr
sleep 3; adb exec-out screencap -p > shots/shortcut-offered.png
adb shell input tap 360 $((top + 21 * 175 / 100))
sleep 2; adb exec-out screencap -p > shots/shortcut-written.png
has 'text="12 Rose Street"' || { echo "the shortcut did not write its pinned text"; exit 1; }
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page pins
sleep 5; adb exec-out screencap -p > shots/pins.png
has 'text="12 Rose Street"' || { echo "the Pinned page does not list the pinned text"; exit 1; }
adb logcat -d > shots/logcat-pins.txt
adb shell am force-stop $P
rec=20260101-000000-000.wav
printf '{"t":%s000,"l":"fa","x":"oldwords","s":false,"a":"%s"}\n' "$(adb shell date +%s | tr -d '\r')" $rec > history.jsonl
adb push history.jsonl /data/local/tmp/ > /dev/null
adb push clips/tape.wav /data/local/tmp/$rec > /dev/null
files=/data/data/$P/files
adb shell "mkdir -p $files/recordings && cp /data/local/tmp/history.jsonl $files/ && cp /data/local/tmp/$rec $files/recordings/ && chown -R $owner $files && restorecon -R $files"
adb logcat -c
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page history
sleep 6; adb exec-out screencap -p > shots/history.png
tap "oldwords" || { echo "the saved dictation is not listed"; adb exec-out screencap -p > shots/ui-fail.png; exit 1; }
sleep 2
adb shell input swipe 360 1200 360 700 400; sleep 2
adb exec-out screencap -p > shots/history-open.png
tap "Play recording" || { echo "the card shows no recording"; exit 1; }
sleep 1; adb exec-out screencap -p > shots/history-playing.png
adb logcat -d | grep 'playing [0-9]* ms' || { echo "the recording did not play"; exit 1; }
# the screen cannot be read while the play line moves: ask until it has ended
asked=0
for _ in $(seq 30); do
  if tap "Write again"; then asked=1; break; fi
  sleep 3
done
[[ $asked == 1 ]] || { echo "the card does not offer to write it again"; exit 1; }
for _ in $(seq 40); do
  if adb logcat -d | grep 'written again' > /dev/null; then break; fi
  sleep 3
done
adb logcat -d | grep 'written again: [0-9]* words' || { echo "the recording was not written out again"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
sleep 3; adb exec-out screencap -p > shots/history-written.png
if look "oldwords"; then echo "the card kept its old words"; exit 1; fi
adb logcat -d > shots/logcat-history.txt
# downloads: an interrupted one says where it stands and goes on from there, and one without a network says why
adb shell am force-stop $P
adb logcat -c
curl -fsSL --retry 3 $src/en-fa.tzf.gz -o en-fa.gz
head -c 10000000 en-fa.gz > en-fa.part
adb push en-fa.part /data/local/tmp/ > /dev/null
adb shell "cp /data/local/tmp/en-fa.part $files/models/en-fa.tzf.gz.part && chown -R $owner $files && restorecon -R $files"
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page languages
sleep 5; adb exec-out screencap -p > shots/download-paused.png
has "Paused at [0-9]*%" || { echo "a half-fetched pack does not say so"; exit 1; }
tap "Resume" || { echo "a half-fetched pack cannot be resumed"; exit 1; }
# asked by what it prints: Android 6 hands no status back through adb shell
there() { [[ $(adb shell "[ -f $files/models/en-fa.tzf ] && echo yes" | tr -d '\r') == yes ]]; }
for _ in $(seq 40); do there && break; sleep 3; done
there || { echo "the resumed download did not finish"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
sleep 2; adb exec-out screencap -p > shots/download-resumed.png
adb shell am force-stop $P
adb shell svc wifi disable; adb shell svc data disable
sleep 5
adb shell am start -W -f 0x10008000 -n $P/.SettingsActivity --es page languages
sleep 5
tap "Download" || { echo "no pack is offered for download"; exit 1; }
sleep 5; adb exec-out screencap -p > shots/download-offline.png
has "No internet connection" || { echo "a download without a network does not say why"; adb logcat -d | grep -E "Dictagram|AndroidRuntime" | tail -20; exit 1; }
has 'text="Retry"' || { echo "a stopped download cannot be retried"; exit 1; }
adb shell svc wifi enable; adb shell svc data enable
adb logcat -d > shots/logcat-downloads.txt
# SSLHandshakeException: an old Android that cannot reach GitHub (see App.kt)
if grep -E "FATAL EXCEPTION|Fatal signal|UnsatisfiedLinkError|SSLHandshakeException|extra root certificate" shots/logcat-before.txt shots/logcat.txt shots/logcat-clips.txt shots/logcat-popup.txt shots/logcat-scripts.txt shots/logcat-pins.txt shots/logcat-history.txt shots/logcat-downloads.txt; then exit 1; fi
adb shell "pidof $P || ps | grep $P"
