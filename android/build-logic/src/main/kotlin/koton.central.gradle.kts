// Signs a library, and writes it to the directory that the bundle for Maven Central is made of.

plugins {
    `maven-publish`
    signing
}

publishing {
    repositories {
        maven {
            name = "staging"
            url = uri(layout.settingsDirectory.dir("build/staging"))
        }
    }
}

tasks.withType<PublishToMavenRepository>().named { it.endsWith("ToStagingRepository") }.configureEach {
    mustRunAfter(":deleteStaging")
}

// The key is in the environment or in the properties of the user, and only the publication needs it.
val signingKey = providers.gradleProperty("signingKey").orNull

if (signingKey != null) {
    signing {
        useInMemoryPgpKeys(signingKey, providers.gradleProperty("signingPassword").orNull)
        sign(publishing.publications)
    }
}
