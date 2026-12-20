package it.deduzzo.jarvis_ccode

import android.content.pm.ApplicationInfo
import android.os.Build
import android.os.Bundle
import android.view.WindowManager
import io.flutter.embedding.android.FlutterFragmentActivity

// FlutterFragmentActivity: serve alla finestra della biometria di Android.
class MainActivity : FlutterFragmentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Nelle app recenti niente anteprima del terminale o dei permessi: Android la scatta
        // prima che Flutter disegni la copertura.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            setRecentsScreenshotEnabled(false)
        } else if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE == 0) {
            // Prima di Android 13 l'unico modo è FLAG_SECURE (vieta anche le schermate).
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }
}
