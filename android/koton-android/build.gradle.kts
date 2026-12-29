import kotlinx.validation.KotlinApiBuildTask

plugins {
    id("koton.native-library")
}

description = "Japanese text layout with ruby, emphasis marks, and vertical writing for Android."

android {
    namespace = "me.yu7400ki.koton"

    defaultConfig {
        minSdk = 31
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        consumerProguardFiles("consumer-rules.pro")
    }
}

// Apps do not use the bindings, whose names are public because UniFFI has no other setting.
tasks.named<KotlinApiBuildTask>("apiBuild") {
    ignoredPackages.add("me.yu7400ki.koton.ffi")
}

dependencies {
    implementation(libs.androidx.annotation)
    implementation(libs.jna) {
        artifact {
            type = "aar"
        }
    }

    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testRuntimeOnly(libs.jna)

    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.junit)
}

tasks.withType<Test>().configureEach {
    val fixtures = layout.settingsDirectory.dir("../fixtures")
    inputs.dir(fixtures).withPropertyName("fixtures").withPathSensitivity(PathSensitivity.RELATIVE)
    systemProperty("koton.fixtures", fixtures.asFile.path)
}
