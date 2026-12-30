import kotlinx.validation.KotlinApiBuildTask

plugins {
    id("koton.misuse-check")
    id("koton.native-library")
}

description = "Japanese text layout with ruby, emphasis marks, and vertical writing for Android."

val testedBuildType = providers.gradleProperty("koton.testBuildType").getOrElse("debug")

android {
    namespace = "me.yu7400ki.koton"

    defaultConfig {
        minSdk = 31
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }

    testBuildType = testedBuildType

    // The tests in `sharedTest` run both on the platform of the build and on devices.
    sourceSets {
        for (name in listOf("test", "androidTest")) {
            named(name) {
                kotlin.directories.add("src/sharedTest/kotlin")
                resources.directories.add("../../fixtures/fonts")
            }
        }
        named("androidTest") {
            assets.directories.add("../../fixtures/fonts/minimal")
        }
    }
}

/** Copies the tables that the tests of Rust read too. */
abstract class CopyTables : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val tables: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @get:Inject
    abstract val files: FileSystemOperations

    @TaskAction
    fun copy() {
        files.sync {
            from(tables)
            into(outputDirectory)
        }
    }
}

val copyTables =
    tasks.register<CopyTables>("copyTables") {
        // The directory of the tables also has `fonts`, which would hide the resources of Robolectric with this name.
        tables.from("../../fixtures/plain-text.json", "../../fixtures/places.json")
    }

androidComponents {
    onVariants { variant ->
        for (component in variant.nestedComponents) {
            component.sources.resources?.addGeneratedSourceDirectory(copyTables) { it.outputDirectory }
        }
    }
}

// Apps do not use the bindings, whose names are public because UniFFI has no other setting.
tasks.named<KotlinApiBuildTask>("apiBuild") {
    ignoredPackages.add("me.yu7400ki.koton.ffi")
}

val testsWithoutLibrary = "*WithoutNativeLibraryTest"

val testWithoutNativeLibrary =
    tasks.register<Test>("testWithoutNativeLibrary") {
        group = "verification"
        description = "Runs the tests for a platform without the native library."
        val unitTest = tasks.named<Test>("test${testedBuildType.replaceFirstChar(Char::uppercase)}UnitTest").get()
        testClassesDirs = unitTest.testClassesDirs
        classpath = unitTest.classpath
        systemProperties.remove("jna.library.path")
        filter.includeTestsMatching(testsWithoutLibrary)
    }

tasks.withType<Test>().configureEach {
    if (name != "testWithoutNativeLibrary") {
        filter.excludeTestsMatching(testsWithoutLibrary)
    }
}

tasks.named("check") {
    dependsOn(testWithoutNativeLibrary)
}

dependencies {
    implementation(libs.androidx.annotation)
    implementation(libs.jna) {
        artifact {
            type = "aar"
        }
    }

    testImplementation(libs.androidx.test.junit)
    testImplementation(libs.robolectric)
    testRuntimeOnly(libs.jna)

    androidTestImplementation(libs.androidx.test.junit)
    androidTestImplementation(libs.androidx.test.runner)
}
