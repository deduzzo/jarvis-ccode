# Animazione del README

`index.html` disegna l'animazione (24 secondi, dati inventati). Per rigenerare `../mosaico.gif`:

```sh
cd docs/immagini/animazione && mkdir -p f
PLAYWRIGHT=/percorso/node_modules/playwright node cattura.cjs   # 288 fotogrammi in f/, usa Google Chrome
ffmpeg -framerate 12 -i f/%04d.png -vf "scale=1100:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle" -loop 0 ../mosaico.gif
rm -r f
```

Aggiornala quando cambia l'aspetto dell'app.
