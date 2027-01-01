import me.yu7400ki.koton.gradle.CheckDependencies
import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.KotlinVersion
import org.w3c.dom.Element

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
    val directory = testFiles.get().dir(name).asFile
    systemProperty("java.io.tmpdir", directory.path)
    doFirst { directory.mkdirs() }
    finalizedBy(deleteTestFiles)
}

androidComponents {
    onVariants(selector().withBuildType("release")) { variant ->
        val checkDependencies =
            tasks.register<CheckDependencies>("checkDependencies") {
                group = "verification"
                description = "Checks that the library does not bring Material into the apps that use it."
                library.set(variant.runtimeConfiguration.incoming.resolutionResult.rootComponent)
                forbiddenGroups.set(listOf("androidx.compose.material", "androidx.compose.material3"))
            }
        tasks.named("check") {
            dependsOn(checkDependencies)
        }
    }
}

// The libraries use parts of each other that change with every version, so an app has to have one version of them all.
configurations.named("api") {
    dependencies.withType<ProjectDependency>().all {
        dependencyConstraints.add(
            project.dependencies.constraints.create("$group:$name") {
                version { strictly(project.version.toString()) }
                because("the libraries of koton work only with the same version of each other")
            }
        )
    }
}

publishing {
    repositories {
        // `tools/consumer` takes the libraries from here.
        maven {
            name = "build"
            url = uri(layout.settingsDirectory.dir("build/repository"))
        }
    }
    publications {
        register<MavenPublication>("release") {
            afterEvaluate {
                from(components["release"])
            }
            pom {
                // Maven reads the version of a dependency as a wish, unless it is a range.
                withXml {
                    val dependencies = asElement().getElementsByTagName("dependency")
                    for (index in 0..<dependencies.length) {
                        val dependency = dependencies.item(index) as Element
                        val child = { tag: String -> dependency.getElementsByTagName(tag).item(0) }
                        if (child("groupId").textContent == project.group) {
                            child("version").textContent = "[${project.version}]"
                        }
                    }
                }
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
