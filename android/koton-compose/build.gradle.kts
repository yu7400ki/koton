plugins {
    id("koton.android-library")
    id("org.jetbrains.kotlin.plugin.compose")
}

description = "A reader for Japanese text in vertical and horizontal lines in Compose."

android {
    namespace = "me.yu7400ki.koton.compose"
    resourcePrefix = "koton_compose_"

    defaultConfig {
        minSdk = 31
    }

    sourceSets {
        named("test") {
            resources.directories.add("../../fixtures/fonts/minimal")
            kotlin.directories.add("../koton-pager/src/testSupport/kotlin")
        }
    }
}

kotlin {
    explicitApi()
}

// The unit tests lay text out on the platform of the build.
val hostLibraryDirectory = project(":koton-android").layout.buildDirectory.dir("generated/koton/host")

tasks.withType<Test>().configureEach {
    dependsOn(":koton-android:buildHostLibrary")
    inputs.dir(hostLibraryDirectory).withPropertyName("hostLibrary").withPathSensitivity(PathSensitivity.NAME_ONLY)
    systemProperty("jna.library.path", hostLibraryDirectory.get().asFile.path)
}

dependencies {
    api(project(":koton-android"))
    api(project(":koton-pager"))
    api(libs.androidx.compose.foundation)

    debugImplementation(libs.androidx.compose.ui.test.manifest)
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
    testRuntimeOnly(libs.jna)
}
