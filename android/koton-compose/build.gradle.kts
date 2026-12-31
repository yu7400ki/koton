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
            resources.directories.add("../../fixtures/fonts")
            resources.directories.add("../../fixtures/fonts/minimal")
            kotlin.directories.add("../koton-pager/src/testSupport/kotlin")
        }
    }
}

kotlin {
    explicitApi()
}

// The unit tests lay text out on the platform of the build, apart from those of the JVM without the native library.
val hostLibraryDirectory = project(":koton-android").layout.buildDirectory.dir("generated/koton/host")
val testsWithoutLibrary = "**/WithoutLibraryTest.class"

tasks.withType<Test>().matching { it.name.endsWith("UnitTest") }.configureEach {
    dependsOn(":koton-android:buildHostLibrary")
    inputs.dir(hostLibraryDirectory).withPropertyName("hostLibrary").withPathSensitivity(PathSensitivity.NAME_ONLY)
    systemProperty("jna.library.path", hostLibraryDirectory.get().asFile.path)
    exclude(testsWithoutLibrary)
}

val testWithoutLibrary = tasks.register<Test>("testWithoutLibrary") {
    group = LifecycleBasePlugin.VERIFICATION_GROUP
    description = "Runs the tests of the JVM that cannot load the native library."
    // A provider of the task would run the tests with the library first.
    val unitTest = { tasks.named<Test>("testDebugUnitTest").get() }
    dependsOn(provider { unitTest().taskDependencies })
    testClassesDirs = files({ unitTest().testClassesDirs })
    classpath = files({ unitTest().classpath })
    include(testsWithoutLibrary)
}

tasks.named("check") { dependsOn(testWithoutLibrary) }

dependencies {
    api(project(":koton-android"))
    api(project(":koton-pager"))
    api(libs.androidx.compose.foundation)
    implementation(libs.androidx.activity.compose)

    debugImplementation(libs.androidx.compose.ui.test.manifest)
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.robolectric)
    testRuntimeOnly(libs.jna)
}
