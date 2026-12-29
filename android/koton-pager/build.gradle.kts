plugins {
    id("koton.android-library")
    id("org.jetbrains.kotlin.plugin.compose")
}

description = "Page turning for books and comics in Compose."

android {
    namespace = "me.yu7400ki.koton.pager"
    resourcePrefix = "koton_pager_"

    defaultConfig {
        minSdk = 21
    }

    sourceSets {
        named("test") {
            kotlin.directories.add("src/testSupport/kotlin")
        }
    }
}

kotlin {
    explicitApi()
}

dependencies {
    api(libs.androidx.compose.foundation)

    debugImplementation(libs.androidx.compose.ui.test.manifest)
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
}
