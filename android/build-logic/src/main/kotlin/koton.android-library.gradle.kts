import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.KotlinVersion

plugins {
    id("com.android.library")
    id("koton.api-check")
    id("koton.central")
    id("koton.kdoc-jar")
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
                    developerConnection = "scm:git:ssh://git@github.com/yu7400ki/koton.git"
                }
                developers {
                    developer {
                        id = "yu7400ki"
                        name = "yu7400ki"
                        url = "https://github.com/yu7400ki"
                    }
                }
            }
        }
    }
}
