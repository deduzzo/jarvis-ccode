#!/bin/zsh
# Rifà le icone dell'app per iOS e Android da quella del Mac (crates/finestra/risorse/icona.svg).
# Servono rsvg-convert e magick. iOS vuole un quadrato pieno senza trasparenza (gli angoli li
# arrotonda il sistema); Android ha l'icona adattiva (primo piano e fondo) e quella classica.
set -e
cd "$(dirname "$0")/.."
SVG=../crates/finestra/risorse/icona.svg
T=$(mktemp -d)
# Il quadrato delle app del Mac, senza margine e senza angoli arrotondati.
sed -e 's/viewBox="0 0 1024 1024"/viewBox="100 100 824 824"/' -e 's/ rx="185"//g' "$SVG" > "$T/pieno.svg"
rsvg-convert -w 1024 -h 1024 "$T/pieno.svg" -o "$T/pieno-alfa.png"
magick "$T/pieno-alfa.png" -background '#0b1430' -flatten -alpha off "$T/pieno.png"

# iOS: ogni misura scritta in Contents.json.
IOS=ios/Runner/Assets.xcassets/AppIcon.appiconset
for f in $IOS/Icon-App-*.png; do
  nome=${f:t:r}            # Icon-App-20x20@2x
  lato=${${nome#Icon-App-}%%x*}
  scala=${nome##*@}; scala=${scala%x}
  px=$(( ${lato%.*} * scala ))
  [[ $lato == 83.5 ]] && px=$(( 167 ))
  magick "$T/pieno.png" -resize ${px}x${px} -strip "$f"
done

# Android classica: il quadrato con gli angoli arrotondati del Mac.
rsvg-convert -w 1024 -h 1024 "$SVG" -o "$T/mac.png"
magick "$T/mac.png" -crop 824x824+100+100 +repage "$T/tonda.png"
for d in mdpi:48 hdpi:72 xhdpi:96 xxhdpi:144 xxxhdpi:192; do
  magick "$T/tonda.png" -resize ${d#*:}x${d#*:} -strip android/app/src/main/res/mipmap-${d%%:*}/ic_launcher.png
done
# Android adattiva: il primo piano sono le tessere senza fondo, dentro la zona sicura (66 su
# 108); il fondo è la stessa sfumatura del Mac.
grep -v 'fill="url(#fondo)"' "$T/pieno.svg" > "$T/tessere.svg"
rsvg-convert -w 1024 -h 1024 "$T/tessere.svg" -o "$T/tessere.png"
for d in mdpi:108 hdpi:162 xhdpi:216 xxhdpi:324 xxxhdpi:432; do
  lato=${d#*:}
  dentro=$(( lato * 66 / 108 ))
  magick "$T/tessere.png" -resize ${dentro}x${dentro} -background none -gravity center -extent ${lato}x${lato} -strip \
    android/app/src/main/res/mipmap-${d%%:*}/ic_launcher_foreground.png
done
mkdir -p android/app/src/main/res/mipmap-anydpi-v26
cat > android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/fondo_icona"/>
    <foreground android:drawable="@mipmap/ic_launcher_foreground"/>
</adaptive-icon>
XML
cat > android/app/src/main/res/drawable/fondo_icona.xml <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android" android:shape="rectangle">
    <gradient android:angle="270" android:startColor="#16244A" android:endColor="#060A18"/>
</shape>
XML
rm -rf "$T"
echo "icone rifatte"
