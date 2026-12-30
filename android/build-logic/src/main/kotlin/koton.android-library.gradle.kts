import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.KotlinVersion

plugins {
    id("com.android.library")
    id("koton.api-check")
    id("koton.ktlint")
    `maven-publish`
}

val libs = extensions.getByType<VersionCatalogsExtension>().named("libs")

fun requiredVersion(name: String) = libs.findVersion(name).get().requiredVersion

android {
    compileSdk = requiredVersion("compileSdk").toInt()

    defaultConfig {
        aarMetadata {
            minCompileSdk = requiredVersion("compileSdk").toInt()
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    lint {
        // The versions are the lowest that offer what the libraries need, because their users have to follow them.
        disable += "GradleDependency"
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
        }
    }

    publishing {
        singleVariant("release") {
            withSourcesJar()
            withJavadocJar()
        }
    }
}

kotlin {
    coreLibrariesVersion = requiredVersion("kotlinStdlib")
    compilerOptions {
        val language = KotlinVersion.fromVersion(requiredVersion("kotlinLanguage"))
        languageVersion.set(language)
        apiVersion.set(language)
        jvmTarget.set(JvmTarget.JVM_11)
        allWarningsAsErrors.set(true)
    }
}

// The tests leave fonts and native libraries among the temporary files, and cannot delete a library that they loaded.
val testFiles = layout.buildDirectory.dir("tmp/testFiles")

val deleteTestFiles =
    tasks.register<Delete>("deleteTestFiles") {
        description = "Deletes the temporary files of the tests."
        delete(testFiles)
    }

tasks.withType<Test>().configureEach {
    val directory = testFiles.get().dir(name).asFile
    systemProperty("java.io.tmpdir", directory.path)
    doFirst { directory.mkdirs() }
    finalizedBy(deleteTestFiles)
}

publishing {
    publications {
        register<MavenPublication>("release") {
            afterEvaluate {
                from(components["release"])
            }
            pom {
                name = project.name
                description = provider { project.description }
                url = "https://github.com/yu7400ki/koton"
                licenses {
                    license {
                        name = "MIT"
                        url = "https://opensource.org/license/mit"
                    }
                    license {
                        name = "Apache-2.0"
                        url = "https://www.apache.org/licenses/LICENSE-2.0"
                    }
                }
                scm {
                    url = "https://github.com/yu7400ki/koton"
                    connection = "scm:git:https://github.com/yu7400ki/koton.git"
                }
                developers {
                    developer {
                        id = "yu7400ki"
                    }
                }
            }
        }
    }
}
