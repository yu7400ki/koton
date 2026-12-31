import com.android.build.api.artifact.SingleArtifact
import me.yu7400ki.koton.gradle.CheckApkAlignment
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("koton.ktlint")
}

android {
    namespace = "me.yu7400ki.koton.sample"
    val (major, minor) =
        libs.versions.sampleCompileSdk
            .get()
            .split('.')
            .map(String::toInt)
    compileSdk = major
    compileSdkMinor = minor
    ndkVersion = libs.versions.ndk.get()

    defaultConfig {
        applicationId = "me.yu7400ki.koton.sample"
        minSdk = 31
        targetSdk = major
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

/** Copies the chapters of the novel, and the font under the name that the examples use. */
abstract class CopyAssets : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val chapters: ConfigurableFileCollection

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val font: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDirectory: DirectoryProperty

    @get:Inject
    abstract val files: FileSystemOperations

    @TaskAction
    fun copy() {
        files.sync {
            from(chapters) { into("chapters") }
            from(font) { rename { "NotoSerifJP-Regular.otf" } }
            into(outputDirectory)
        }
    }
}

val copyAssets =
    tasks.register<CopyAssets>("copyAssets") {
        chapters.from(fileTree("../../fixtures/texts") { include("*.txt") })
        font.set(file("../../fixtures/fonts/KotonTestSerif-Regular.otf"))
    }

/** Checks that each example in Kotlin of a document is a file of the sample, and that it names the [libraries]. */
abstract class CheckExamples : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val document: RegularFileProperty

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val sources: ConfigurableFileCollection

    @get:Input
    abstract val libraries: SetProperty<String>

    @TaskAction
    fun check() {
        val files = sources.map { it.readText().replaceFirst(Regex("^package .*\\n"), "").trim() }
        val text = document.get().asFile.readText()
        val examples =
            Regex("```kotlin\n(.*?)```", RegexOption.DOT_MATCHES_ALL)
                .findAll(text)
                .map { it.groupValues[1] }
                .toList()
        if (examples.isEmpty()) throw GradleException("The document has no example in Kotlin.")
        val unknown = examples.filter { it.trim() !in files }
        if (unknown.isNotEmpty()) throw GradleException("No file of the sample has this example:\n${unknown.first()}")
        val named = Regex("me\\.yu7400ki\\.koton:[^\"`]*").findAll(text).map { it.value }.toSet()
        if (named != libraries.get()) throw GradleException("The document names $named instead of ${libraries.get()}.")
    }
}

val checkExamples =
    tasks.register<CheckExamples>("checkExamples") {
        group = "verification"
        description = "Checks that the sample has the examples of the README."
        document.set(file("../../README.md"))
        sources.from(fileTree("src/main/kotlin/samples"))
        libraries.set(listOf("koton-android", "koton-pager", "koton-compose").map { "${project.group}:$it:$version" })
    }

tasks.named("check") {
    dependsOn(checkExamples)
}

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(copyAssets) { it.outputDirectory }
    }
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
    implementation(project(":koton-compose"))
    implementation(libs.androidx.activity.sampleCompose)
    implementation(libs.androidx.annotation)
    implementation(libs.androidx.compose.sampleFoundation)
    implementation(libs.androidx.compose.ui.tooling.preview)
    debugImplementation(libs.androidx.compose.ui.tooling)
}
