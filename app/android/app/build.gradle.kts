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

    buildTypes {
        release {
            // La firma vera la mette l'utente con la sua chiave; qui solo quella di debug.
            signingConfig = signingConfigs.getByName("debug")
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
