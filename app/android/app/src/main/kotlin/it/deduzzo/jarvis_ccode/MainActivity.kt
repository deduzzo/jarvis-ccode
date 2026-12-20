package it.deduzzo.jarvis_ccode

import android.Manifest
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import io.flutter.embedding.android.FlutterFragmentActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

// FlutterFragmentActivity: serve alla finestra della biometria di Android.
class MainActivity : FlutterFragmentActivity() {
    companion object {
        // Il ricevitore ProvaPush di debug usa solo questa chiave, mai il Keystore dell'app.
        const val PREFISSO_PROVA = "prova:"
        var chiaveProva: ByteArray? = null
            private set
    }

    private var canale: MethodChannel? = null
    private var attesaPermesso: MethodChannel.Result? = null

    /** Il tocco che ha aperto l'app, finché l'app non lo chiede. */
    private var iniziale: Map<String, String>? = null

    private val debug get() = applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Nelle app recenti niente anteprima del terminale o dei permessi: Android la scatta
        // prima che Flutter disegni la copertura.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            setRecentsScreenshotEnabled(false)
        } else if (!debug) {
            // Prima di Android 13 l'unico modo è FLAG_SECURE (vieta anche le schermate).
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
        tocco(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        tocco(intent)
    }

    private fun tocco(i: Intent?) {
        val azione = i?.getStringExtra(NotificheCifrate.EXTRA_AZIONE) ?: return
        val blob = i.getStringExtra(NotificheCifrate.EXTRA_BLOB) ?: return
        i.removeExtra(NotificheCifrate.EXTRA_AZIONE)
        val t = mapOf("azione" to azione, "blob" to blob)
        iniziale = t
        canale?.invokeMethod("risposta", t)
    }

    private fun firebase(): Boolean = try {
        FirebaseApp.getApps(this).isNotEmpty()
    } catch (e: Exception) {
        false
    }

    override fun configureFlutterEngine(engine: FlutterEngine) {
        super.configureFlutterEngine(engine)
        MethodChannel(engine.dartExecutor.binaryMessenger, "jarvis/riquadro").setMethodCallHandler { chiamata, r ->
            val n = chiamata.arguments as? Int
            if (chiamata.method == "attese" && n != null) {
                WidgetAttese.aggiorna(this, n)
                r.success(null)
            } else {
                r.notImplemented()
            }
        }
        val c = MethodChannel(engine.dartExecutor.binaryMessenger, "jarvis/notifiche")
        c.setMethodCallHandler { chiamata, r ->
            when (chiamata.method) {
                "chiediPermesso" -> {
                    val provvisorio = (chiamata.arguments as? Map<*, *>)?.get("provvisorio") == true
                    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                        checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
                    ) {
                        r.success(true)
                    } else if (provvisorio) {
                        // Solo la prova completa: il permesso lo dà lo script con adb.
                        r.success(false)
                    } else {
                        attesaPermesso?.success(false)
                        attesaPermesso = r
                        requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 41)
                    }
                }
                "token" -> {
                    if (firebase()) {
                        FirebaseMessaging.getInstance().token.addOnCompleteListener { t ->
                            val v = if (t.isSuccessful) t.result else NotificheCifrate.token(this)
                            if (v != null) NotificheCifrate.salvaToken(this, v)
                            r.success(v?.let { mapOf("piattaforma" to "fcm", "token" to it) })
                        }
                    } else if (debug) {
                        // Emulatore senza progetto Firebase: la prova consegna con il ricevitore
                        // di debug; un token finto basta perché il Mac scriva le notifiche.
                        r.success(mapOf("piattaforma" to "fcm", "token" to "emulatore"))
                    } else {
                        r.success(null)
                    }
                }
                "problema" -> r.success(if (firebase()) null else "notifiche Android non configurate")
                "salvaChiave" -> r.success(NotificheCifrate.salvaChiave(this, chiamata.arguments as ByteArray))
                "chiave" -> r.success(NotificheCifrate.chiave(this))
                "salvaChiaveProva" -> if (debug) {
                    chiaveProva = chiamata.arguments as ByteArray
                    r.success(null)
                } else r.notImplemented()
                "chiaveProva" -> if (debug) r.success(chiaveProva) else r.notImplemented()
                "iniziale" -> {
                    r.success(iniziale)
                    iniziale = null
                }
                "consegnate" -> {
                    val chiave = chiaveProva
                    if (!debug || chiave == null) {
                        r.notImplemented()
                    } else {
                        val nm = getSystemService(android.app.NotificationManager::class.java)
                        r.success(
                            nm?.activeNotifications?.mapNotNull {
                                if (it.tag?.startsWith(PREFISSO_PROVA) != true) return@mapNotNull null
                                val blob = it.notification.extras.getString("jc") ?: return@mapNotNull null
                                if (NotificheCifrate.apriConUna(blob, chiave) == null) return@mapNotNull null
                                mapOf(
                                    "titolo" to (it.notification.extras.getCharSequence(android.app.Notification.EXTRA_TITLE)?.toString() ?: ""),
                                    "blob" to blob,
                                )
                            } ?: emptyList<Map<String, String>>(),
                        )
                    }
                }
                "pulisci" -> {
                    NotificheCifrate.pulisci(this)
                    r.success(null)
                }
                else -> r.notImplemented()
            }
        }
        canale = c
    }

    override fun onRequestPermissionsResult(codice: Int, permessi: Array<out String>, esiti: IntArray) {
        super.onRequestPermissionsResult(codice, permessi, esiti)
        if (codice == 41) {
            attesaPermesso?.success(esiti.firstOrNull() == PackageManager.PERMISSION_GRANTED)
            attesaPermesso = null
        }
    }
}
