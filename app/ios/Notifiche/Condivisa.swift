import CryptoKit
import os
import Foundation
import Security
import UserNotifications

/// Solo esiti, mai chiavi né contenuti.
let registro = Logger(subsystem: "it.deduzzo.jarvisccode", category: "notifiche")

// Usato sia dall'app sia dall'estensione delle notifiche.

/// Il contenuto in chiaro (lo stesso JSON di `protocollo::notifica::ContenutoNotifica`).
struct ContenutoNotifica: Decodable {
  let tipo: String
  let titolo: String
  let testo: String
  let sessione: UInt64
  let numero: UInt64
  let consentibile: Bool

  private enum CodingKeys: String, CodingKey { case tipo, titolo, testo, sessione, numero, consentibile }

  init(from d: Decoder) throws {
    let c = try d.container(keyedBy: CodingKeys.self)
    tipo = try c.decode(String.self, forKey: .tipo)
    titolo = try c.decode(String.self, forKey: .titolo)
    testo = try c.decode(String.self, forKey: .testo)
    sessione = try c.decodeIfPresent(UInt64.self, forKey: .sessione) ?? 0
    numero = try c.decodeIfPresent(UInt64.self, forKey: .numero) ?? 0
    consentibile = try c.decodeIfPresent(Bool.self, forKey: .consentibile) ?? false
  }

  /// I pulsanti: Consenti e Nega solo per un permesso letto per intero, Nega per gli altri
  /// permessi, «Apri» per il resto. Tutti aprono l'app, che chiede la biometria.
  var categoria: String {
    guard tipo == "permesso" else { return "JC_ATTESA" }
    return consentibile ? "JC_CONSENTI" : "JC_PERMESSO"
  }

  /// Stesso dato aggiuntivo del Mac: un blob di un altro uso non si apre.
  static let aad = Data("jarvis-ccode/notifica/1".utf8)

  /// Le chiavi salvate sono una per Mac abbinato, una dopo l'altra (32 byte ciascuna): la
  /// notifica si apre con quella del Mac che l'ha mandata.
  static func apriConUna(_ blob: String, chiavi: Data) -> (notifica: ContenutoNotifica, gruppo: String)? {
    guard !chiavi.isEmpty, chiavi.count % 32 == 0 else { return nil }
    for i in 0..<(chiavi.count / 32) {
      let k = chiavi.subdata(in: (chiavi.startIndex + i * 32)..<(chiavi.startIndex + i * 32 + 32))
      if let n = apri(blob, chiave: k, silenzioso: true) {
        // Il gruppo locale dipende sia dal Mac sia dalla sessione e resta uguale
        // se cambia l'ordine dei Mac nel portachiavi.
        let sotto = HMAC<SHA256>.authenticationCode(for: Data("jarvis-ccode/gruppo-ios/1".utf8), using: SymmetricKey(data: k))
        let gruppo = HMAC<SHA256>.authenticationCode(for: Data(String(n.sessione).utf8), using: SymmetricKey(data: Data(sotto)))
        return (n, Data(gruppo).base64EncodedString())
      }
    }
    registro.notice("notifica non decifrata con nessuna chiave")
    return nil
  }

  static func apri(_ blob: String, chiave: Data, silenzioso: Bool = false) -> ContenutoNotifica? {
    guard chiave.count == 32, let dati = Data(base64Encoded: blob), dati.count > 28 else { return nil }
    do {
      let scatola = try ChaChaPoly.SealedBox(combined: dati)
      let chiaro = try ChaChaPoly.open(scatola, using: SymmetricKey(data: chiave), authenticating: aad)
      return try JSONDecoder().decode(ContenutoNotifica.self, from: chiaro)
    } catch {
      if !silenzioso { registro.notice("notifica non decifrata: \(String(describing: error), privacy: .public)") }
      return nil
    }
  }
}

/// Le chiavi delle notifiche (una per Mac, 32 byte ciascuna) nel portachiavi condiviso fra app ed estensione, leggibile dopo il
/// primo sblocco e mai copiata in backup su un altro telefono.
enum ChiaveNotifiche {
  static let servizio = "it.deduzzo.jarvisccode.notifiche"
  static let conto = "chiave"

  /// `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.condivisa`, dall'Info.plist.
  static var gruppo: String? {
    Bundle.main.object(forInfoDictionaryKey: "GruppoPortachiavi") as? String
  }

  private static func base() -> [String: Any] {
    var q: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: servizio,
      kSecAttrAccount as String: conto,
    ]
    if let g = gruppo, !g.isEmpty { q[kSecAttrAccessGroup as String] = g }
    return q
  }

  static func leggi() -> Data? {
    var q = base()
    q[kSecReturnData as String] = true
    q[kSecMatchLimit as String] = kSecMatchLimitOne
    var r: CFTypeRef?
    let esito = SecItemCopyMatching(q as CFDictionary, &r)
    guard esito == errSecSuccess else {
      registro.notice("chiave delle notifiche non letta: \(esito, privacy: .public)")
      return nil
    }
    return r as? Data
  }

  @discardableResult
  static func salva(_ k: Data) -> Bool {
    SecItemDelete(base() as CFDictionary)
    var q = base()
    q[kSecValueData as String] = k
    q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    let esito = SecItemAdd(q as CFDictionary, nil)
    if esito != errSecSuccess { registro.error("chiave delle notifiche non salvata: \(esito, privacy: .public)") }
    return esito == errSecSuccess
  }
}

/// Quello che fa l'estensione a ogni notifica: titolo, testo, gruppo e pulsanti dal blob decifrato,
/// oppure il ripiego. Sta qui perché lo usa anche l'app (la prova completa lo esegue sul blob
/// arrivato, visto che `simctl push` consegna senza passare dall'estensione).
@discardableResult
func preparaNotifica(_ c: UNMutableNotificationContent, chiave: Data? = ChiaveNotifiche.leggi()) -> Bool {
  if let blob = c.userInfo["jc"] as? String,
     let chiave,
     let (n, gruppo) = ContenutoNotifica.apriConUna(blob, chiavi: chiave) {
    c.title = n.titolo
    c.body = n.testo
    c.threadIdentifier = "jc-\(gruppo)"
    c.categoryIdentifier = n.categoria
    registro.notice("notifica decifrata")
    return true
  }
  let conBlob = c.userInfo["jc"] is String ? "sì" : "no"
  registro.notice("notifica col ripiego (blob: \(conBlob, privacy: .public))")
  c.categoryIdentifier = "JC_ATTESA"
  return false
}
