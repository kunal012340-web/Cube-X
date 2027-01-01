#!/usr/bin/env bash
# Installs the APK on the running emulator, walks the launcher and records screenshots and logs.
set -u
mkdir -p results
pkg=dev.horizon.android.dev
apk=$(find apk -name '*-x86_64.apk' | head -1)
[ -n "$apk" ] || apk=$(find apk -name '*.apk' | head -1)
echo "apk $apk"
adb install -r "$apk" 2>&1 | tee results/install.txt
adb shell getprop ro.product.cpu.abilist | tee results/abi.txt
activity=$(adb shell cmd package resolve-activity --brief "$pkg" | tail -1 | tr -d '\r')
shot() {
  adb exec-out screencap -p > "results/$1.png"
  echo "$1 pid=$(adb shell pidof "$pkg" | tr -d '\r')" | tee -a results/steps.txt
}
adb logcat -c
adb shell am start -W -n "$activity" | tee results/start.txt
sleep 2; shot 01-after-2s
sleep 8; shot 02-after-10s
adb shell input tap 1200 540
sleep 60; shot 03-after-70s
adb shell input keyevent KEYCODE_HOME; sleep 3
adb shell am start -n "$activity"; sleep 8; shot 04-resumed
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 3; sleep 8; shot 05-rotated
adb shell settings put system user_rotation 1; sleep 8; shot 06-rotated-back
# Sidebar entries, as fractions of the screen so any size works.
size=$(adb exec-out screencap -p | python3 -c 'import sys,struct;d=sys.stdin.buffer.read(24);print(*struct.unpack(">II",d[16:24]))')
read -r w h <<< "$size"
echo "screen $w x $h" | tee -a results/steps.txt
n=7
for entry in mods:265 packs:361 shaders:457 installed:553 settings:648 skins:744 play:170; do
  name=${entry%:*}; y=${entry#*:}
  adb shell input tap $((w * 160 / 2400)) $((h * y / 1080)); sleep 7
  shot "$(printf '%02d' $n)-$name"; n=$((n + 1))
done
adb logcat -d > results/logcat.txt
grep -E "FATAL|panicked|AndroidRuntime|signal [0-9]+ \(SIG|ANR in" results/logcat.txt | head -60 > results/crashes.txt
exit 0
