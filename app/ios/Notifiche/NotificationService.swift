import UserNotifications
import os

/// Decifra le notifiche di Jarvis CCode prima che compaiano. Apple consegna solo il ripiego
/// («Jarvis CCode» / «Una sessione ti aspetta») e un blob cifrato con la chiave nota a Mac e
/// telefono; qui, sul telefono, il blob diventa titolo, testo e pulsanti. Senza chiave (app mai
/// aperta, chiave cambiata) resta il ripiego.
final class NotificationService: UNNotificationServiceExtension {
  private var consegna: ((UNNotificationContent) -> Void)?
  private var contenuto: UNMutableNotificationContent?

  override func didReceive(
    _ request: UNNotificationRequest,
    withContentHandler contentHandler: @escaping (UNNotificationContent) -> Void
  ) {
    let c = (request.content.mutableCopy() as? UNMutableNotificationContent) ?? UNMutableNotificationContent()
    consegna = contentHandler
    contenuto = c
    preparaNotifica(c)
    contentHandler(c)
    consegna = nil
  }

  override func serviceExtensionTimeWillExpire() {
    if let c = contenuto, let f = consegna {
      f(c)
      consegna = nil
    }
  }
}

