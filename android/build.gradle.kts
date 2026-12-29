plugins {
    id("koton.ktlint")
}

tasks.named("check") {
    dependsOn(gradle.includedBuild("build-logic").task(":check"))
}
