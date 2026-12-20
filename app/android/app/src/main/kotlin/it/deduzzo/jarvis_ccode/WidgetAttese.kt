package it.deduzzo.jarvis_ccode

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import java.text.DateFormat
import java.util.Date

/**
 * Il riquadro della schermata Home: quante sessioni aspettano l'utente, e a che ora l'app l'ha
 * saputo. Solo il numero: niente nomi, progetti o comandi.
 */
class WidgetAttese : AppWidgetProvider() {
    override fun onUpdate(ctx: Context, gestore: AppWidgetManager, ids: IntArray) {
        disegna(ctx, gestore, ids)
    }

    companion object {
        private const val PREFERENZE = "riquadro"

        fun aggiorna(ctx: Context, n: Int) {
            ctx.getSharedPreferences(PREFERENZE, Context.MODE_PRIVATE).edit()
                .putInt("n", n).putLong("t", System.currentTimeMillis()).apply()
            val g = AppWidgetManager.getInstance(ctx)
            disegna(ctx, g, g.getAppWidgetIds(ComponentName(ctx, WidgetAttese::class.java)))
        }

        private fun disegna(ctx: Context, g: AppWidgetManager, ids: IntArray) {
            val p = ctx.getSharedPreferences(PREFERENZE, Context.MODE_PRIVATE)
            val n = if (p.contains("n")) p.getInt("n", 0) else null
            val apri = PendingIntent.getActivity(
                ctx, 0, Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            for (id in ids) {
                val v = RemoteViews(ctx.packageName, R.layout.widget_attese)
                if (n == null) {
                    v.setTextViewText(R.id.numero, "–")
                    v.setTextViewText(R.id.testo, "Apri l'app per collegarti al Mac")
                    v.setTextViewText(R.id.ora, "")
                } else {
                    v.setTextViewText(R.id.numero, n.toString())
                    v.setTextViewText(R.id.testo, if (n == 1) "ti aspetta" else "ti aspettano")
                    v.setTextViewText(R.id.ora, "alle " + DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(p.getLong("t", 0))))
                }
                v.setOnClickPendingIntent(R.id.radice, apri)
                g.updateAppWidget(id, v)
            }
        }
    }
}
