import CryptoKit
import Foundation
import Security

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

  static func apri(_ blob: String, chiave: Data) -> ContenutoNotifica? {
    guard chiave.count == 32, let dati = Data(base64Encoded: blob), dati.count > 28 else { return nil }
    do {
      let scatola = try ChaChaPoly.SealedBox(combined: dati)
      let chiaro = try ChaChaPoly.open(scatola, using: SymmetricKey(data: chiave), authenticating: aad)
      return try JSONDecoder().decode(ContenutoNotifica.self, from: chiaro)
    } catch {
      return nil
    }
  }
}

/// La chiave delle notifiche nel portachiavi condiviso fra app ed estensione, leggibile dopo il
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
    guard SecItemCopyMatching(q as CFDictionary, &r) == errSecSuccess else { return nil }
    return r as? Data
  }

  @discardableResult
  static func salva(_ k: Data) -> Bool {
    SecItemDelete(base() as CFDictionary)
    var q = base()
    q[kSecValueData as String] = k
    q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    return SecItemAdd(q as CFDictionary, nil) == errSecSuccess
  }
}
