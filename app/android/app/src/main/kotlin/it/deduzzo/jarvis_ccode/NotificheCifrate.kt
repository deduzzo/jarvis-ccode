package it.deduzzo.jarvis_ccode

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.IvParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.json.JSONObject

/**
 * Le notifiche cifrate di Jarvis CCode. Google consegna solo un blob cifrato con la chiave nota
 * a Mac e telefono; qui diventa titolo, testo e pulsanti. La chiave sta nelle preferenze private
 * dell'app, a sua volta cifrata con una chiave AES del Keystore che non esce dal telefono.
 */
object NotificheCifrate {
    private const val PREFERENZE = "jarvis_notifiche"
    private const val VOCE_CHIAVE = "chiave"
    private const val VOCE_TOKEN = "token"
    private const val ALIAS = "jarvis_notifiche"
    private const val CANALE = "attese"
    private val AAD = "jarvis-ccode/notifica/1".toByteArray()

    const val EXTRA_AZIONE = "jc_azione"
    const val EXTRA_BLOB = "jc_blob"

    private fun involucro(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        g.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return g.generateKey()
    }

    fun salvaChiave(ctx: Context, k: ByteArray): Boolean = try {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, involucro())
        val v = Base64.encodeToString(c.iv, Base64.NO_WRAP) + ":" + Base64.encodeToString(c.doFinal(k), Base64.NO_WRAP)
        ctx.getSharedPreferences(PREFERENZE, Context.MODE_PRIVATE).edit().putString(VOCE_CHIAVE, v).commit()
    } catch (e: Exception) {
        false
    }

    fun chiave(ctx: Context): ByteArray? = try {
        val v = ctx.getSharedPreferences(PREFERENZE, Context.MODE_PRIVATE).getString(VOCE_CHIAVE, null) ?: return null
        val (iv, ct) = v.split(":").map { Base64.decode(it, Base64.NO_WRAP) }
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.DECRYPT_MODE, involucro(), GCMParameterSpec(128, iv))
        c.doFinal(ct)
    } catch (e: Exception) {
        null
    }

    fun salvaToken(ctx: Context, t: String) {
        ctx.getSharedPreferences(PREFERENZE, Context.MODE_PRIVATE).edit().putString(VOCE_TOKEN, t).apply()
    }

    fun token(ctx: Context): String? = ctx.getSharedPreferences(PREFERENZE, Context.MODE_PRIVATE).getString(VOCE_TOKEN, null)

    /** Il contenuto in chiaro, o `null` se la chiave non è quella giusta (o Android < 9). */
    fun apri(blob: String, chiave: ByteArray): JSONObject? = try {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P || chiave.size != 32) {
            null
        } else {
            val dati = Base64.decode(blob, Base64.DEFAULT)
            val c = Cipher.getInstance("ChaCha20/Poly1305/NoPadding")
            c.init(Cipher.DECRYPT_MODE, SecretKeySpec(chiave, "ChaCha20"), IvParameterSpec(dati.copyOfRange(0, 12)))
            c.updateAAD(AAD)
            JSONObject(String(c.doFinal(dati, 12, dati.size - 12), Charsets.UTF_8))
        }
    } catch (e: Exception) {
        null
    }

    /**
     * Le chiavi salvate sono una per Mac abbinato, una dopo l'altra (32 byte ciascuna): la
     * notifica si apre con quella del Mac che l'ha mandata.
     */
    fun apriConUna(blob: String, chiavi: ByteArray): JSONObject? {
        if (chiavi.isEmpty() || chiavi.size % 32 != 0) return null
        for (i in 0 until chiavi.size / 32) {
            apri(blob, chiavi.copyOfRange(i * 32, i * 32 + 32))?.let { return it }
        }
        return null
    }

    private fun azione(ctx: Context, azione: String, blob: String, collasso: String): PendingIntent {
        val i = Intent(ctx, MainActivity::class.java).apply {
            // Android ignora gli extra quando confronta due PendingIntent. Usiamo
            // l'intero identificatore opaco del Mac e dell'attesa per ogni pulsante.
            action = "${ctx.packageName}.$azione.$collasso"
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
            putExtra(EXTRA_AZIONE, azione)
            putExtra(EXTRA_BLOB, blob)
        }
        return PendingIntent.getActivity(ctx, 0, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }

    /**
     * Mostra la notifica. Tutti i pulsanti aprono l'app, che chiede la biometria; Consenti solo
     * per un permesso letto per intero. Senza chiave resta il testo di ripiego.
     */
    fun mostra(ctx: Context, blob: String, collasso: String, chiavi: ByteArray? = chiave(ctx)) {
        val nm = ctx.getSystemService(NotificationManager::class.java) ?: return
        nm.createNotificationChannel(NotificationChannel(CANALE, "Aspettano te", NotificationManager.IMPORTANCE_HIGH))
        val n = chiavi?.let { apriConUna(blob, it) }
        val b = Notification.Builder(ctx, CANALE)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(n?.optString("titolo")?.takeIf { it.isNotEmpty() } ?: "Jarvis CCode")
            .setContentText(n?.optString("testo")?.takeIf { it.isNotEmpty() } ?: "Una sessione ti aspetta")
            .setStyle(Notification.BigTextStyle().bigText(n?.optString("testo") ?: "Una sessione ti aspetta"))
            .setAutoCancel(true)
            .addExtras(android.os.Bundle().apply { putString("jc", blob) })
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setContentIntent(azione(ctx, "apri", blob, collasso))
        if (n?.optString("tipo") == "permesso") {
            if (n.optBoolean("consentibile")) {
                b.addAction(Notification.Action.Builder(null, "Consenti…", azione(ctx, "consenti", blob, collasso)).build())
            }
            b.addAction(Notification.Action.Builder(null, "Nega", azione(ctx, "nega", blob, collasso)).build())
        }
        try {
            nm.notify(collasso, 1, b.build())
        } catch (e: SecurityException) {
            // Permesso delle notifiche negato: niente da mostrare.
        }
    }

    fun pulisci(ctx: Context) {
        ctx.getSystemService(NotificationManager::class.java)?.cancelAll()
    }
}
