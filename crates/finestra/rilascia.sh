#!/bin/zsh
# Pubblica una versione di Jarvis CCode su GitHub: rilascia.sh 0.2.0
# Le voci sotto «## [Unreleased]» di CHANGELOG.md diventano la versione nuova, con data e ora
# italiane, e le note della release. Aggiorna la versione, prova tutto, impacchetta (l'app
# mostra il changelog di quel momento), fa commit e tag, e crea la release con
# jarvis-ccode-X.zip e jarvis-ccode-X.zip.sha256 (i file che l'aggiornamento automatico cerca).
set -e
cd "$(dirname "$0")/../.."
V="$1"
[[ "$V" =~ '^[0-9]+\.[0-9]+\.[0-9]+$' ]] || { echo "uso: rilascia.sh X.Y.Z"; exit 2; }
C=CHANGELOG.md
voci=$(awk '/^## \[Unreleased\]/{d=1; next} /^## \[/{d=0} d && /^- /{n++} END{print n+0}' "$C")
[ "$voci" -gt 0 ] || { echo "$C: nessuna voce sotto [Unreleased]: scrivi le novità prima di rilasciare"; exit 1; }
[ "$(git rev-parse --abbrev-ref HEAD)" = "main" ] || { echo "solo da main"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "ci sono modifiche non committate"; exit 1; }
git rev-parse "v$V" >/dev/null 2>&1 && { echo "v$V esiste già"; exit 1; }
# Fino al commit si torna indietro da soli se qualcosa fallisce.
torna() { git checkout -- Cargo.toml Cargo.lock "$C" 2>/dev/null; echo "rilascio annullato: niente è stato pubblicato"; }
trap torna ERR
sed -i '' "s/^version = \".*\"/version = \"$V\"/" Cargo.toml
D=$(TZ=Europe/Rome date '+%Y-%m-%d %H:%M')
awk -v t="v$V" -v d="$D" '/^## \[Unreleased\]/ && !f { print "## [Unreleased]\n\n## [" t "] - " d; f=1; next } { print }' "$C" > "$C.nuovo" && mv "$C.nuovo" "$C"
NOTE=$(awk -v t="## [v$V]" 'index($0, t) == 1 {d=1; next} /^## \[/{d=0} d' "$C" | sed '/./,$!d')
# Il Terminale del Mac parte da 256 file aperti, pochi per le prove in parallelo.
ulimit -n 4096 2>/dev/null || true
cargo test --workspace >/dev/null
# La CI su GitHub (macOS, Linux, Windows) deve essere verde sull'ultimo commit spinto.
if [ -z "${SENZA_CI:-}" ]; then
  CI=$(gh run list -c "$(git rev-parse HEAD)" -w ci --json conclusion -q '[.[].conclusion] | if length == 0 then "assente" elif any(. == "") then "in corso" elif all(. == "success") then "verde" else "rossa" end' 2>/dev/null || echo assente)
  [ "$CI" = verde ] || { echo "CI $CI su $(git rev-parse --short HEAD): aspetta che sia verde, o SENZA_CI=1 $0 $V"; false; }
fi
./crates/finestra/impacchetta.sh >/dev/null
mkdir -p target/rilasci
# Notarizzazione: solo se l'app è firmata Developer ID e c'è il profilo «jarvis-ccode» salvato con
# `xcrun notarytool store-credentials jarvis-ccode`. Apple controlla l'app e le si attacca il
# biglietto, così si apre senza avvisi anche fuori dal Mac di chi la crea.
NOTA=""
# Manda un file ad Apple e aspetta l'esito controllando ogni 30 s (fino a 2 ore): `--wait` cade
# sui timeout di rete mentre Apple lavora ancora. Poi attacca il biglietto (riprova: arriva in ritardo).
notarizza() {
  local f="$1" invio="$2" id stato
  id=$(xcrun notarytool submit "$invio" --keychain-profile "$NOTA" 2>&1 | awk '/^ *id:/{print $2; exit}')
  [ -n "$id" ] || { echo "notarizzazione: invio non riuscito"; return 1; }
  echo "notarizzazione di $(basename "$f"): richiesta $id"
  for _ in {1..240}; do
    stato=$(xcrun notarytool info "$id" --keychain-profile "$NOTA" 2>/dev/null | awk '/status:/{print $2}')
    case "$stato" in
      Accepted) break ;;
      Invalid|Rejected) xcrun notarytool log "$id" --keychain-profile "$NOTA"; return 1 ;;
    esac
    sleep 30
  done
  [ "$stato" = Accepted ] || { echo "notarizzazione: nessuna risposta da Apple in 2 ore ($id)"; return 1; }
  for _ in {1..10}; do xcrun stapler staple "$f" >/dev/null && return 0; sleep 30; done
  echo "notarizzazione accettata ma biglietto non attaccato a $f"; return 1
}
if codesign -dvv "target/Jarvis CCode.app" 2>&1 | grep -q 'Authority=Developer ID Application' \
   && xcrun notarytool history --keychain-profile jarvis-ccode >/dev/null 2>&1; then
  NOTA=jarvis-ccode
  ditto -c -k --keepParent "target/Jarvis CCode.app" target/rilasci/da-notarizzare.zip
  notarizza "target/Jarvis CCode.app" target/rilasci/da-notarizzare.zip
  rm -f target/rilasci/da-notarizzare.zip
elif [ -z "${SENZA_NOTARIZZAZIONE:-}" ]; then
  # Senza firma Developer ID o senza profilo l'app chiederebbe conferme a chi la scarica:
  # meglio fermarsi che pubblicarla così senza accorgersene.
  echo "manca la firma Developer ID o il profilo «jarvis-ccode»: niente notarizzazione."
  echo "Per pubblicare lo stesso: SENZA_NOTARIZZAZIONE=1 $0 $V"
  false
fi
Z="target/rilasci/jarvis-ccode-$V.zip"
rm -f "$Z"
ditto -c -k --keepParent "target/Jarvis CCode.app" "$Z"
( cd target/rilasci && shasum -a 256 "jarvis-ccode-$V.zip" > "jarvis-ccode-$V.zip.sha256" )
# L'immagine disco da scaricare per la prima installazione (trascina in Applicazioni).
G=$(./crates/finestra/crea-dmg.sh 2>/dev/null | tail -1)
if [ -n "$NOTA" ]; then
  notarizza "$G" "$G"
fi
git add Cargo.toml Cargo.lock "$C"
git commit -q -m "rilascio $V"
trap - ERR
git tag -a "v$V" -m "Jarvis CCode $V"
git push -q origin main "v$V"
gh release create "v$V" "$G" "$Z" "$Z.sha256" --title "Jarvis CCode $V" --notes "$NOTE" || {
  echo "tag v$V pubblicato ma release non creata; per finire:"
  echo "  gh release create v$V $Z $Z.sha256 --title 'Jarvis CCode $V' --notes '...'"
  exit 1
}
echo "pubblicata v$V"
