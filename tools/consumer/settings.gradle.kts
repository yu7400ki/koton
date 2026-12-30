pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        // The libraries of this repository, which `./gradlew publishReleasePublicationToBuildRepository` builds.
        exclusiveContent {
            forRepository { maven { url = uri("../../android/build/repository") } }
            filter { includeGroup("me.yu7400ki.koton") }
        }
        google()
        mavenCentral()
    }
}

rootProject.name = "consumer"

include(":app")
