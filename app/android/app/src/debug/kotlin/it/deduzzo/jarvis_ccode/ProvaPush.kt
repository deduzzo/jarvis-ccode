package it.deduzzo.jarvis_ccode

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

/**
 * Solo nelle build di debug: la prova completa consegna la notifica scritta dal ponte come la
 * consegnerebbe Google, senza un progetto Firebase.
 *
 *   adb shell am broadcast -n it.deduzzo.jarvisccode/it.deduzzo.jarvis_ccode.ProvaPush --es jc BLOB --es collasso r7
 */
class ProvaPush : BroadcastReceiver() {
    override fun onReceive(ctx: Context, i: Intent) {
        val blob = i.getStringExtra("jc") ?: return
        val chiave = MainActivity.chiaveProva ?: return
        val collasso = i.getStringExtra("collasso") ?: "jc"
        NotificheCifrate.mostra(ctx, blob, MainActivity.PREFISSO_PROVA + collasso, chiave)
    }
}
