plugins {
    base
    id("org.jlleitschuh.gradle.ktlint")
}

val libs = extensions.getByType<VersionCatalogsExtension>().named("libs")

ktlint {
    version.set(libs.findVersion("ktlint").get().requiredVersion)
}
