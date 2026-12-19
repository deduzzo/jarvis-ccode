#!/bin/zsh
# Pubblica una versione di Jarvis CCode su GitHub: rilascia.sh 0.2.0 "cosa cambia"
# Aggiorna la versione, prova tutto, impacchetta, fa commit e tag, e crea la release con
# jarvis-ccode-X.zip e jarvis-ccode-X.zip.sha256 (i file che l'aggiornamento automatico cerca).
set -e
cd "$(dirname "$0")/../.."
V="$1"; NOTE="${2:-Jarvis CCode $1}"
[[ "$V" =~ '^[0-9]+\.[0-9]+\.[0-9]+$' ]] || { echo "uso: rilascia.sh X.Y.Z [note]"; exit 2; }
[ "$(git rev-parse --abbrev-ref HEAD)" = "main" ] || { echo "solo da main"; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "ci sono modifiche non committate"; exit 1; }
git rev-parse "v$V" >/dev/null 2>&1 && { echo "v$V esiste già"; exit 1; }
# Fino al commit si torna indietro da soli se qualcosa fallisce.
torna() { git checkout -- Cargo.toml Cargo.lock 2>/dev/null; echo "rilascio annullato: niente è stato pubblicato"; }
trap torna ERR
sed -i '' "s/^version = \".*\"/version = \"$V\"/" Cargo.toml
cargo test --workspace >/dev/null
./crates/finestra/impacchetta.sh >/dev/null
mkdir -p target/rilasci
Z="target/rilasci/jarvis-ccode-$V.zip"
rm -f "$Z"
ditto -c -k --keepParent "target/Jarvis CCode.app" "$Z"
( cd target/rilasci && shasum -a 256 "jarvis-ccode-$V.zip" > "jarvis-ccode-$V.zip.sha256" )
git add Cargo.toml Cargo.lock
git commit -q -m "rilascio $V"
trap - ERR
git tag -a "v$V" -m "Jarvis CCode $V"
git push -q origin main "v$V"
gh release create "v$V" "$Z" "$Z.sha256" --title "Jarvis CCode $V" --notes "$NOTE" || {
  echo "tag v$V pubblicato ma release non creata; per finire:"
  echo "  gh release create v$V $Z $Z.sha256 --title 'Jarvis CCode $V' --notes '...'"
  exit 1
}
echo "pubblicata v$V"
