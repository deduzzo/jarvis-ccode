package it.deduzzo.jarvis_ccode

import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/** Riceve da Google i messaggi di soli dati e li mostra decifrati. */
class JarvisFcm : FirebaseMessagingService() {
    override fun onMessageReceived(m: RemoteMessage) {
        val blob = m.data["jc"] ?: return
        NotificheCifrate.mostra(this, blob, m.data["collasso"] ?: "jc")
    }

    override fun onNewToken(token: String) {
        // L'app lo manda al Mac al prossimo collegamento.
        NotificheCifrate.salvaToken(this, token)
    }
}
