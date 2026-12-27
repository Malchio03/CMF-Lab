plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "dev.cmflab.companion"
    compileSdk = 37

    defaultConfig {
        applicationId = "dev.cmflab.companion"
        minSdk = 31 // the Bluetooth permissions of Android 12, without the older location-based ones
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    lint {
        warningsAsErrors = true
        // newer versions of libraries are a decision, not a defect
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
        // a check inside the lifecycle library that this version of lint cannot load; not about our code
        disable += "ObsoleteLintCustomCheck"
    }
}

dependencies {
    implementation(project(":core"))
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.material3)
    implementation(libs.activity.compose)
    implementation(libs.core.ktx)

    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.junit)
}
