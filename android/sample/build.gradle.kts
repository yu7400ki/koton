import com.android.build.api.artifact.SingleArtifact
import me.yu7400ki.koton.gradle.CheckApkAlignment
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("koton.ktlint")
}

android {
    namespace = "me.yu7400ki.koton.sample"
    compileSdk =
        libs.versions.compileSdk
            .get()
            .toInt()
    ndkVersion = libs.versions.ndk.get()

    defaultConfig {
        applicationId = "me.yu7400ki.koton.sample"
        minSdk = 31
        targetSdk = compileSdk
        versionCode = 1
        versionName = version.toString()
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
            signingConfig = signingConfigs["debug"]
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    sourceSets {
        named("main") {
            assets.directories.add("../../fixtures/fonts")
        }
    }

    lint {
        disable += "GradleDependency"
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_11)
        allWarningsAsErrors.set(true)
    }
}

androidComponents {
    onVariants(selector().withBuildType("release")) { variant ->
        val checkApkAlignment =
            tasks.register<CheckApkAlignment>("checkApkAlignment") {
                group = "verification"
                description = "Checks that the uncompressed native libraries of the APK start at pages of 16 KB."
                apk.set(variant.artifacts.get(SingleArtifact.APK))
                buildTools.set(sdkComponents.sdkDirectory.map { it.dir("build-tools/${android.buildToolsVersion}") })
            }
        tasks.named("check") {
            dependsOn(checkApkAlignment)
        }
    }
}

dependencies {
    implementation(project(":koton-android"))
    implementation(libs.androidx.annotation)
}
