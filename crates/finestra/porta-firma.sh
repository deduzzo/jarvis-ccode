#!/bin/bash
# Porta su un altro Mac ciò che serve per firmare e pubblicare Jarvis CCode.
#
#   Sul Mac che pubblica già:  ./crates/finestra/porta-firma.sh esporta
#   Sul Mac nuovo:             ./crates/finestra/porta-firma.sh importa <cartella>
#
# Nella cartella finisce la chiave privata del certificato, protetta dalla password che scegli.
# Non va nel progetto né in un cloud: passala con AirDrop e cancellala appena hai importato.
set -euo pipefail
umask 077

PORTACHIAVI="${REGIA_PORTACHIAVI:-$HOME/Library/Keychains/login.keychain-db}"
FIRMA="$HOME/.jarvis-ccode-firma"
PROFILO="Jarvis_CCode_Developer_ID.provisionprofile"
CARTELLA="$HOME/firma-jarvis-ccode"

errore() { echo "ERRORE: $*" >&2; exit 1; }

esporta() {
  [ -e "$CARTELLA" ] && errore "esiste già $CARTELLA: guardala e toglila prima di rifare."
  [ -f "$FIRMA/$PROFILO" ] || errore "manca $FIRMA/$PROFILO."
  local p1 p2
  read -r -s -p "Scegli una password per proteggere il certificato: " p1; echo
  read -r -s -p "Ripetila: " p2; echo
  [ "$p1" = "$p2" ] || errore "le due password sono diverse."
  [ "${#p1}" -ge 8 ] || errore "servono almeno 8 caratteri."

  # Si lavora a parte: se qualcosa va storto non resta una cartella a metà.
  LAVORO=$(mktemp -d); trap 'rm -rf "$LAVORO"' EXIT
  mkdir "$LAVORO/firma"
  cat > "$LAVORO/esporta.swift" <<'SWIFT'
import Foundation
import Security

func esci(_ s: String) -> Never { FileHandle.standardError.write((s + "\n").data(using: .utf8)!); exit(1) }
let (percorso, uscita) = (CommandLine.arguments[1], CommandLine.arguments[2])
// La password arriva dall'ingresso: fra gli argomenti la vedrebbero gli altri programmi.
guard let password = readLine() else { esci("manca la password") }
var portachiavi: SecKeychain?
guard SecKeychainOpen(percorso, &portachiavi) == errSecSuccess, let portachiavi else { esci("il portachiavi non si apre") }
let cerca: [CFString: Any] = [
    kSecClass: kSecClassIdentity, kSecReturnRef: true, kSecMatchLimit: kSecMatchLimitAll, kSecMatchSearchList: [portachiavi],
]
var trovate: CFTypeRef?
SecItemCopyMatching(cerca as CFDictionary, &trovate)
// Solo i certificati per distribuire: gli altri del portachiavi non servono e non si toccano.
let scelte = ((trovate as? [SecIdentity]) ?? []).filter {
    var c: SecCertificate?
    guard SecIdentityCopyCertificate($0, &c) == errSecSuccess, let c else { return false }
    let nome = SecCertificateCopySubjectSummary(c) as String? ?? ""
    guard nome.hasPrefix("Developer ID Application:") else { return false }
    print("  \(nome)")
    return true
}
if scelte.isEmpty { esci("nessun certificato «Developer ID Application» con la sua chiave privata") }
var p = SecItemImportExportKeyParameters()
p.version = UInt32(SEC_KEY_IMPORT_EXPORT_PARAMS_VERSION)
p.passphrase = Unmanaged.passRetained(password as CFString as CFTypeRef)
var dati: CFData?
let esito = SecItemExport(scelte as CFArray, .formatPKCS12, [], &p, &dati)
guard esito == errSecSuccess, let dati else { esci("esportazione non riuscita: \(SecCopyErrorMessageString(esito, nil) as String? ?? "\(esito)")") }
guard FileManager.default.createFile(atPath: uscita, contents: dati as Data, attributes: [.posixPermissions: 0o600]) else { esci("non riesco a scrivere il file") }
SWIFT
  echo "Certificati trovati (se macOS lo chiede, consenti l'uso della chiave):"
  printf '%s\n' "$p1" | xcrun swift -suppress-warnings "$LAVORO/esporta.swift" "$PORTACHIAVI" "$LAVORO/firma/certificato.p12"
  cp "$FIRMA/$PROFILO" "$LAVORO/firma/"
  # I certificati intermedi di Apple: senza, sul Mac nuovo la firma non risulterebbe valida.
  security find-certificate -a -c "Developer ID Certification Authority" -p > "$LAVORO/firma/intermedi.pem" 2>/dev/null || true
  mv "$LAVORO/firma" "$CARTELLA"
  echo
  echo "Fatto: $CARTELLA"
  echo "Passala all'altro Mac con AirDrop. La password tienila tu: non scriverla nella cartella."
  if [ -z "${REGIA_PORTACHIAVI:-}" ]; then open -R "$CARTELLA" || true; fi
}

importa() {
  local da="${1:-}"
  [ -n "$da" ] || errore "indica la cartella: porta-firma.sh importa ~/Downloads/firma-jarvis-ccode"
  [ -f "$da/certificato.p12" ] && [ -f "$da/$PROFILO" ] || errore "in $da mancano il certificato o il profilo."
  if [ -f "$FIRMA/$PROFILO" ] && ! cmp -s "$da/$PROFILO" "$FIRMA/$PROFILO"; then
    errore "c'è già un altro $FIRMA/$PROFILO: non lo sovrascrivo."
  fi
  if [ -s "$da/intermedi.pem" ]; then
    security import "$da/intermedi.pem" -k "$PORTACHIAVI" >/dev/null 2>&1 || true
  fi
  echo "macOS ti chiede la password scelta sull'altro Mac."
  # Solo codesign può usare la chiave senza chiedere.
  security import "$da/certificato.p12" -k "$PORTACHIAVI" -f pkcs12 -T /usr/bin/codesign
  mkdir -p "$FIRMA"; chmod 700 "$FIRMA"; cp "$da/$PROFILO" "$FIRMA/"
  security find-identity -v -p codesigning | grep -q '"Developer ID Application:' \
    || errore "il certificato c'è ma non risulta valido per firmare."
  echo "Certificato e profilo a posto."
  if xcrun notarytool history --keychain-profile jarvis-ccode >/dev/null 2>&1; then
    echo "Notarizzazione già a posto."
  else
    echo
    echo "Ultimo passo: le credenziali per la notarizzazione. Le chiede Apple, qui sotto."
    xcrun notarytool store-credentials jarvis-ccode
  fi
  echo
  echo "Tutto pronto. Ora cancella $da da tutti e due i Mac e svuota il Cestino."
}

case "${1:-}" in
  esporta) esporta ;;
  importa) importa "${2:-}" ;;
  *) echo "Uso: $0 esporta | importa <cartella>" >&2; exit 2 ;;
esac
