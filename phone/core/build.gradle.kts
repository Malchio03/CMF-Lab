plugins {
    alias(libs.plugins.kotlin.jvm)
}

// No Android here: everything in this module runs, and is tested, on a plain JVM.
kotlin {
    jvmToolchain(21)
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
        allWarningsAsErrors = true
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

dependencies {
    compileOnly(libs.json) // Android brings its own
    testImplementation(libs.junit.jupiter)
    testImplementation(libs.json)
    testRuntimeOnly(libs.junit.launcher)
}

tasks.test {
    useJUnitPlatform()
    // the vectors every implementation shares
    val vectors = rootDir.resolve("../protocol/vectors.json")
    inputs.file(vectors)
    systemProperty("cmflab.vectors", vectors.path)
}
