import Foundation
import Security
#if canImport(ActivityKit)
import ActivityKit
#endif

// Usato sia dall'app sia dall'estensione del widget: solo quante cose aspettano l'utente e
// quando l'app l'ha saputo. Mai nomi di sessioni, comandi o progetti.

/// Il conto delle attese nel portachiavi condiviso fra app ed estensioni.
enum ContoAttese {
  static let servizio = "it.deduzzo.jarvisccode.riquadro"
  static let conto = "attese"

  /// `$(AppIdentifierPrefix)it.deduzzo.jarvisccode.riquadro`, dall'Info.plist: un gruppo solo
  /// per il conto, così il widget non vede le chiavi delle notifiche.
  static var gruppo: String? {
    Bundle.main.object(forInfoDictionaryKey: "GruppoRiquadro") as? String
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

  /// Numero e momento dell'ultimo aggiornamento (nil: mai saputo).
  static func leggi() -> (numero: Int, ora: Date)? {
    var q = base()
    q[kSecReturnData as String] = true
    q[kSecMatchLimit as String] = kSecMatchLimitOne
    var r: CFTypeRef?
    guard SecItemCopyMatching(q as CFDictionary, &r) == errSecSuccess,
          let d = r as? Data,
          let j = try? JSONSerialization.jsonObject(with: d) as? [String: Any],
          let n = j["n"] as? Int, let t = j["t"] as? Double else { return nil }
    return (n, Date(timeIntervalSince1970: t))
  }

  @discardableResult
  static func salva(_ n: Int) -> Bool {
    guard let d = try? JSONSerialization.data(withJSONObject: ["n": n, "t": Date().timeIntervalSince1970]) else { return false }
    SecItemDelete(base() as CFDictionary)
    var q = base()
    q[kSecValueData as String] = d
    q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    return SecItemAdd(q as CFDictionary, nil) == errSecSuccess
  }
}

/// Il testo per un numero di attese.
func testoAttese(_ n: Int) -> String {
  switch n {
  case 0: return "Niente ti aspetta"
  case 1: return "1 sessione ti aspetta"
  default: return "\(n) sessioni ti aspettano"
  }
}

#if canImport(ActivityKit)
/// La Live Activity: «3 sessioni ti aspettano». Si aggiorna solo ad app aperta (niente push
/// verso le Live Activity: Apple vedrebbe il numero).
@available(iOS 16.1, *)
struct AtteseAttivita: ActivityAttributes {
  struct ContentState: Codable, Hashable {
    var numero: Int
    var ora: Date
  }
}
#endif
