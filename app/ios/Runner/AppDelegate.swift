import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate {
  /// Copre l'app quando esce di scena: l'istantanea del selettore delle app non mostra il
  /// terminale né i permessi. Nativa, perché iOS la scatta prima che Flutter ridisegni.
  private var copertura: UIView?

  override func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
  ) -> Bool {
    GeneratedPluginRegistrant.register(with: self)
    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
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
