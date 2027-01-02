import com.android.build.api.artifact.SingleArtifact
import me.yu7400ki.koton.gradle.CheckApkAlignment
import me.yu7400ki.koton.gradle.CollectAppLicenses
import org.gradle.api.artifacts.component.ModuleComponentIdentifier
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("koton.app-licenses")
    id("koton.ktlint")
}

android {
    namespace = "me.yu7400ki.koton.aozora"
    val (major, minor) =
        libs.versions.sampleCompileSdk
            .get()
            .split('.')
            .map(String::toInt)
    compileSdk = major
    compileSdkMinor = minor
    ndkVersion = libs.versions.ndk.get()

    defaultConfig {
        applicationId = "me.yu7400ki.koton.aozora"
        minSdk = 31
        targetSdk = major
        versionName = "0.1.0"
        versionCode = versionName!!.split('.').fold(0) { code, part -> code * 100 + part.toInt() }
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

    // Android can map a font without compression into memory.
    androidResources {
        noCompress += "otf"
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_11)
        allWarningsAsErrors.set(true)
        optIn.addAll(
            "androidx.compose.material3.ExperimentalMaterial3Api",
            "androidx.compose.material3.ExperimentalMaterial3ExpressiveApi"
        )
    }
}

tasks.named<CollectAppLicenses>("collectAppLicenses") {
    part("Google Material Icons", "Apache-2.0", rootProject.file("../LICENSE-APACHE"))
    part("Noto Serif JP", "OFL-1.1", file("src/main/assets/fonts/NotoSerifJP-LICENSE.txt"))
    part("JIS X 0213 の表", "独自のライセンス", file("licenses/jisx0213.txt"))
    part("aozora2html のアクセント文字の表", "CC0-1.0", file("licenses/aozora2html.txt"))
}

// The unit tests lay text out on the platform of the build.
val hostLibraryDirectory = project(":koton-android").layout.buildDirectory.dir("generated/koton/host")

// The tests leave native libraries among the temporary files, and cannot delete a library that they loaded.
val testFiles = layout.buildDirectory.dir("tmp/testFiles")

val deleteTestFiles =
    tasks.register<Delete>("deleteTestFiles") {
        description = "Deletes the temporary files of the tests."
        // Robolectric uses its 200 MB of fonts again. A test that runs while they are written waits for its own files.
        val directories = { testFiles.get().asFile.listFiles().orEmpty().flatMap { it.listFiles().orEmpty().toList() } }
        delete(provider { directories().filter { it.name != "robolectric-nativeruntime-assets" } })
    }

tasks.withType<Test>().configureEach {
    dependsOn(":koton-android:buildHostLibrary")
    inputs.dir(hostLibraryDirectory).withPropertyName("hostLibrary").withPathSensitivity(PathSensitivity.NAME_ONLY)
    systemProperty("jna.library.path", hostLibraryDirectory.get().asFile.path)
    providers.gradleProperty("aozoraTexts").orNull?.let { systemProperty("aozora.texts", it) }
    val directory = testFiles.get().dir(name).asFile
    systemProperty("java.io.tmpdir", directory.path)
    doFirst { directory.mkdirs() }
    finalizedBy(deleteTestFiles)
    // A component without files of its own only points to another one, or has the versions of others.
    val components =
        configurations.named("releaseRuntimeClasspath").map { classpath ->
            classpath.incoming.resolutionResult.allComponents.filter { component ->
                component.id is ModuleComponentIdentifier &&
                    component.variants.none { it.externalVariant.isPresent || "platform" in it.displayName.lowercase() }
            }
        }
    inputs.property("libraries", components.map { found -> found.joinToString(",") { it.id.displayName } })
    doFirst { systemProperty("aozora.libraries", inputs.properties.getValue("libraries")!!) }
}

// The list is not in the repository. These commands in `android` renew the catalog that comes with the app:
//
//     curl -D headers.txt -o list.zip https://www.aozora.gr.jp/index_pages/list_person_all_extended_utf8.zip
//     ./gradlew :aozora:bundleCatalog -Plist=list.zip -Pheaders=headers.txt
tasks.register<JavaExec>("bundleCatalog") {
    description = "Converts the list of the works of Aozora Bunko to the catalog that comes with the app."
    val unitTest = { tasks.named<Test>("testDebugUnitTest").get() }
    dependsOn(provider { unitTest().taskDependencies })
    classpath = files({ unitTest().classpath })
    mainClass.set("me.yu7400ki.koton.aozora.catalog.BundleCatalogKt")
    argumentProviders.add {
        listOf("list", "headers").map { rootProject.file(providers.gradleProperty(it).get()).path } +
            file("src/main/assets/catalog.tsv.gzip").path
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
    implementation(project(":koton-compose"))
    implementation(libs.androidx.activity.sampleCompose)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.sampleFoundation)
    implementation(libs.androidx.navigation3.ui)

    testImplementation(libs.androidx.compose.ui.sampleTest.junit4)
    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testRuntimeOnly(libs.jna)
}
