import org.gradle.api.component.AdhocComponentWithVariants

// Publishes the documentation of a library for Android with the declarations in Kotlin. The Android Gradle plugin would
// show them in Java, with the types of the bytecode.

plugins {
    id("com.android.library")
    id("org.jetbrains.dokka")
    `maven-publish`
}

dokka {
    dokkaSourceSets.configureEach {
        // The bindings of the native library are public only in the bytecode.
        suppressGeneratedFiles.set(true)
    }
}

val kdocJar =
    tasks.register<Jar>("kdocJar") {
        description = "Packs the documentation of the public API."
        archiveClassifier.set("javadoc")
        from(tasks.dokkaGeneratePublicationHtml)
    }

val kdocElements =
    configurations.consumable("kdocElements") {
        attributes {
            attribute(Category.CATEGORY_ATTRIBUTE, objects.named(Category.DOCUMENTATION))
            attribute(DocsType.DOCS_TYPE_ATTRIBUTE, objects.named(DocsType.JAVADOC))
            attribute(Bundling.BUNDLING_ATTRIBUTE, objects.named(Bundling.EXTERNAL))
            attribute(Usage.USAGE_ATTRIBUTE, objects.named(Usage.JAVA_RUNTIME))
        }
        outgoing.artifact(kdocJar)
    }

components.withType<AdhocComponentWithVariants>().named { it == "release" }.configureEach {
    addVariantsFromConfiguration(kdocElements.get()) { mapToOptional() }
}
