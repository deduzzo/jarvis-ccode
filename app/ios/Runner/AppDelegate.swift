import Flutter
import UIKit
import UserNotifications
import WidgetKit
#if canImport(ActivityKit)
import ActivityKit
#endif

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
  #if targetEnvironment(simulator)
  private var chiaveProva: Data?
  #endif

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
    if let registrar = registrar(forPlugin: "JarvisRiquadro") {
      let c = FlutterMethodChannel(name: "jarvis/riquadro", binaryMessenger: registrar.messenger())
      c.setMethodCallHandler { chiamata, risultato in
        guard chiamata.method == "attese", let n = chiamata.arguments as? Int else { return risultato(FlutterMethodNotImplemented) }
        // Solo il numero: il riquadro e la Live Activity non mostrano altro.
        ContoAttese.salva(n)
        WidgetCenter.shared.reloadAllTimelines()
        if #available(iOS 16.2, *) { AttivitaLive.aggiorna(n) }
        risultato(nil)
      }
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
      let prova = (c.arguments as? [String: Any])?["provvisorio"] as? Bool == true
      if prova { opzioni.insert(.provisional) }
      UNUserNotificationCenter.current().requestAuthorization(options: opzioni) { si, _ in
        DispatchQueue.main.async {
          if si && !prova { UIApplication.shared.registerForRemoteNotifications() }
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
    #if targetEnvironment(simulator)
    case "salvaChiaveProva":
      chiaveProva = (c.arguments as? FlutterStandardTypedData)?.data
      r(nil)
    case "chiaveProva":
      r(chiaveProva.map { FlutterStandardTypedData(bytes: $0) })
    case "consegnate":
      // Per la prova completa: le notifiche nel centro notifiche con il titolo mostrato, il blob
      // cifrato e il titolo che ne ricava il codice dell'estensione (`simctl push` consegna
      // senza passare dall'estensione). Niente che il centro notifiche non mostri già.
      guard let chiave = chiaveProva else { return r([]) }
      UNUserNotificationCenter.current().getDeliveredNotifications { ns in
        let v = ns.compactMap { n -> [String: String]? in
          let c = (n.request.content.mutableCopy() as? UNMutableNotificationContent) ?? UNMutableNotificationContent()
          guard preparaNotifica(c, chiave: chiave) else { return nil }
          return [
            "titolo": n.request.content.title,
            "blob": n.request.content.userInfo["jc"] as? String ?? "",
            "estensione": c.title,
            "categoria": c.categoryIdentifier,
          ]
        }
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

  /// Qualche secondo in più in sottofondo: l'app chiude il collegamento con il Mac prima di essere
  /// sospesa, così il Mac sa subito di doverle mandare le notifiche.
  override func applicationDidEnterBackground(_ application: UIApplication) {
    super.applicationDidEnterBackground(application)
    var compito = UIBackgroundTaskIdentifier.invalid
    let fine = {
      if compito != .invalid {
        application.endBackgroundTask(compito)
        compito = .invalid
      }
    }
    compito = application.beginBackgroundTask(withName: "chiudi-collegamento", expirationHandler: fine)
    DispatchQueue.main.asyncAfter(deadline: .now() + 5, execute: fine)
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

/// La Live Activity «3 sessioni ti aspettano»: parte quando qualcosa aspetta, si aggiorna finché
/// l'app è aperta e finisce quando non aspetta più niente.
@available(iOS 16.2, *)
@MainActor
enum AttivitaLive {
  private static var inCorso: Task<Void, Never>?

  static func aggiorna(_ n: Int) {
    // Due Mac possono cambiare il totale quasi insieme. La chiusura per zero
    // attese deve finire prima che si decida se aprire una nuova attività.
    let precedente = inCorso
    inCorso = Task {
      await precedente?.value
      await mostra(n)
    }
  }

  private static func mostra(_ n: Int) async {
    let stato = AtteseAttivita.ContentState(numero: n, ora: Date())
    let contenuto = ActivityContent(state: stato, staleDate: nil)
    let attive = Activity<AtteseAttivita>.activities
    if n == 0 {
      for a in attive { await a.end(contenuto, dismissalPolicy: .immediate) }
      return
    }
    if let a = attive.first {
      await a.update(contenuto)
      return
    }
    guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
    do {
      _ = try Activity.request(attributes: AtteseAttivita(), content: contenuto, pushType: nil)
    } catch {
      registro.notice("live activity non avviata: \(String(describing: error), privacy: .public)")
    }
  }
}
