// Con google-services.json (progetto Firebase dell'utente) Google consegna le notifiche; senza,
// l'app dice «notifiche Android non configurate» e il resto funziona.
val conFirebase = file("google-services.json").exists()

buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        if (File(projectDir, "google-services.json").exists()) classpath("com.google.gms:google-services:4.4.2")
    }
}

plugins {
    id("com.android.application")
    id("kotlin-android")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "it.deduzzo.jarvis_ccode"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    kotlinOptions {
        jvmTarget = JavaVersion.VERSION_11.toString()
    }

    defaultConfig {
        applicationId = "it.deduzzo.jarvisccode"
        // Android 8: biometria con codice di riserva e Keystore affidabile.
        minSdk = 26
        targetSdk = flutter.targetSdkVersion
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    // La chiave definitiva per il Play Store sta fuori dal repository; la password arriva solo
    // dall'ambiente (strumenti/pacchetto-play.sh la prende dal portachiavi). Senza: firma di debug.
    val chiave = file(System.getenv("JARVIS_FIRMA_CHIAVE") ?: "${System.getProperty("user.home")}/.jarvis-ccode-firma/jarvis-ccode-upload.jks")
    val password = System.getenv("JARVIS_FIRMA_PASSWORD")
    val firmaVera = chiave.exists() && !password.isNullOrEmpty()
    signingConfigs {
        if (firmaVera) {
            create("play") {
                storeFile = chiave
                storePassword = password
                keyAlias = "upload"
                keyPassword = password
            }
        }
    }

    buildTypes {
        release {
            signingConfig = if (firmaVera) signingConfigs.getByName("play") else signingConfigs.getByName("debug")
        }
    }
}

flutter {
    source = "../.."
}

dependencies {
    implementation("com.google.firebase:firebase-messaging:25.0.1")
}

if (conFirebase) apply(plugin = "com.google.gms.google-services")
