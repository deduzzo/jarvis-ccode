import Flutter
import UIKit
import UserNotifications

@main
@objc class AppDelegate: FlutterAppDelegate {
  /// Copre l'app quando esce di scena: l'istantanea del selettore delle app non mostra il
  /// terminale né i permessi. Nativa, perché iOS la scatta prima che Flutter ridisegni.
  private var copertura: UIView?

  /// Il canale con l'app: permesso, token, chiave e tocchi sulle notifiche.
  private var canale: FlutterMethodChannel?
  private var tokenApns: String?
  private var attesaToken: [FlutterResult] = []
  private var erroreToken: String?

  /// Il tocco che ha aperto l'app, finché l'app non lo chiede.
  private var iniziale: [String: String]?

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    GeneratedPluginRegistrant.register(with: self)
    let centro = UNUserNotificationCenter.current()
    centro.delegate = self
    centro.setNotificationCategories(categorie())
    if let registrar = registrar(forPlugin: "JarvisNotifiche") {
      let c = FlutterMethodChannel(name: "jarvis/notifiche", binaryMessenger: registrar.messenger())
      c.setMethodCallHandler { [weak self] chiamata, risultato in self?.gestisci(chiamata, risultato) }
      canale = c
    }
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
  }

  /// I pulsanti delle notifiche. Tutti aprono l'app: l'identità del telefono si legge solo a
  /// telefono sbloccato e l'app chiede la biometria; Consenti mostra di nuovo il comando intero.
  private func categorie() -> Set<UNNotificationCategory> {
    let apri = UNNotificationAction(identifier: "apri", title: "Apri", options: [.foreground])
    let consenti = UNNotificationAction(identifier: "consenti", title: "Consenti…", options: [.foreground, .authenticationRequired])
    let nega = UNNotificationAction(identifier: "nega", title: "Nega", options: [.foreground, .destructive, .authenticationRequired])
    return [
      UNNotificationCategory(identifier: "JC_CONSENTI", actions: [consenti, nega], intentIdentifiers: [], options: []),
      UNNotificationCategory(identifier: "JC_PERMESSO", actions: [apri, nega], intentIdentifiers: [], options: []),
      UNNotificationCategory(identifier: "JC_ATTESA", actions: [apri], intentIdentifiers: [], options: []),
      UNNotificationCategory(identifier: "JC", actions: [apri], intentIdentifiers: [], options: []),
    ]
  }

  private func gestisci(_ c: FlutterMethodCall, _ r: @escaping FlutterResult) {
    switch c.method {
    case "chiediPermesso":
      var opzioni: UNAuthorizationOptions = [.alert, .sound, .badge]
      // Solo la prova completa: senza la domanda del sistema, che nessuno toccherebbe.
      if (c.arguments as? [String: Any])?["provvisorio"] as? Bool == true { opzioni.insert(.provisional) }
      UNUserNotificationCenter.current().requestAuthorization(options: opzioni) { si, _ in
        DispatchQueue.main.async {
          if si { UIApplication.shared.registerForRemoteNotifications() }
          r(si)
        }
      }
    case "token":
      if let t = tokenApns {
        r(["piattaforma": "apns", "token": t])
      } else {
        attesaToken.append(r)
        UIApplication.shared.registerForRemoteNotifications()
        // Senza risposta di Apple entro pochi secondi: niente token (l'app va lo stesso).
        DispatchQueue.main.asyncAfter(deadline: .now() + 8) { [weak self] in self?.rispondiToken() }
      }
    case "problema":
      r(erroreToken)
    case "salvaChiave":
      guard let d = c.arguments as? FlutterStandardTypedData else { return r(false) }
      r(ChiaveNotifiche.salva(d.data))
    case "chiave":
      r(ChiaveNotifiche.leggi().map { FlutterStandardTypedData(bytes: $0) })
    case "iniziale":
      r(iniziale)
      iniziale = nil
    #if DEBUG
      case "consegnate":
        // Solo nelle build di prova: le notifiche nel centro notifiche, con il titolo messo
        // dall'estensione (prova che l'ha decifrata) e il blob.
        UNUserNotificationCenter.current().getDeliveredNotifications { ns in
          let v = ns.map { ["titolo": $0.request.content.title, "blob": $0.request.content.userInfo["jc"] as? String ?? ""] }
          DispatchQueue.main.async { r(v) }
        }
    #endif
    case "pulisci":
      UNUserNotificationCenter.current().removeAllDeliveredNotifications()
      r(nil)
    default:
      r(FlutterMethodNotImplemented)
    }
  }

  private func rispondiToken() {
    let attese = attesaToken
    attesaToken = []
    var risposta: Any? = nil
    if let t = tokenApns {
      risposta = ["piattaforma": "apns", "token": t]
    } else {
      #if targetEnvironment(simulator)
        // Il simulatore riceve con `xcrun simctl push` anche senza token di Apple: un token
        // finto basta perché il Mac lo registri e scriva le notifiche della prova.
        risposta = ["piattaforma": "apns", "token": "simulatore"]
      #endif
    }
    for f in attese { f(risposta) }
  }

  override func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
    tokenApns = deviceToken.map { String(format: "%02x", $0) }.joined()
    erroreToken = nil
    rispondiToken()
  }

  override func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
    erroreToken = "Apple non ha dato il token delle notifiche: \(error.localizedDescription)"
    rispondiToken()
  }

  /// Ad app aperta la notifica non si mostra: l'app ha già il banner e la vibrazione.
  override func userNotificationCenter(
    _ center: UNUserNotificationCenter,
    willPresent notification: UNNotification,
    withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
  ) {
    completionHandler([])
  }

  override func userNotificationCenter(
    _ center: UNUserNotificationCenter,
    didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    defer { completionHandler() }
    guard let blob = response.notification.request.content.userInfo["jc"] as? String else { return }
    let azione: String
    switch response.actionIdentifier {
    case "consenti": azione = "consenti"
    case "nega": azione = "nega"
    default: azione = "apri"
    }
    let tocco = ["azione": azione, "blob": blob]
    // L'app riceve il tocco subito se è viva; altrimenti lo chiede con `iniziale` dopo lo sblocco.
    iniziale = tocco
    canale?.invokeMethod("risposta", arguments: tocco)
  }

  override func applicationWillResignActive(_ application: UIApplication) {
    super.applicationWillResignActive(application)
    guard copertura == nil, let finestra = window else { return }
    let v = UIView(frame: finestra.bounds)
    v.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    v.backgroundColor = UIColor(red: 0x0A / 255.0, green: 0x0D / 255.0, blue: 0x14 / 255.0, alpha: 1)
    finestra.addSubview(v)
    copertura = v
  }

  override func applicationDidBecomeActive(_ application: UIApplication) {
    super.applicationDidBecomeActive(application)
    copertura?.removeFromSuperview()
    copertura = nil
  }
}
