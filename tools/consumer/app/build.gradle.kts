import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "me.yu7400ki.koton.consumer"
    compileSdk = 35

    defaultConfig {
        applicationId = "me.yu7400ki.koton.consumer"
        minSdk = 31
        targetSdk = 35
        versionCode = 1
        versionName = "1"
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs["debug"]
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }

    sourceSets {
        named("main") {
            assets.srcDir("../../../fixtures/fonts/minimal")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_1_8)
        allWarningsAsErrors.set(true)
    }
}

val librariesVersion: String =
    Properties().apply { file("../../../android/gradle.properties").reader().use(::load) }.getProperty("version")

dependencies {
    implementation("me.yu7400ki.koton:koton-compose:$librariesVersion")
    implementation("androidx.activity:activity-compose:1.9.3")
}
