plugins {
    id("com.android.application")
}

val voodooCompileSdk = providers.gradleProperty("VOODOO_COMPILE_SDK").orElse("36").get().toInt()
val voodooTargetSdk = providers.gradleProperty("VOODOO_TARGET_SDK").orElse("36").get().toInt()
val voodooApplicationId = providers.gradleProperty("VOODOO_APPLICATION_ID")
    .orElse("com.voodoo.rust.androidtv")
    .get()

android {
    namespace = "com.voodoo.rust.androidtv"
    compileSdk = voodooCompileSdk

    defaultConfig {
        applicationId = voodooApplicationId
        minSdk = 26
        targetSdk = voodooTargetSdk
        versionCode = 1
        versionName = "0.4.0"
        manifestPlaceholders["usesCleartextTraffic"] = "false"
    }

    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDirs("../jniLibs")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}

configurations.configureEach {
    resolutionStrategy.eachDependency {
        if (requested.group == "org.jetbrains.kotlin" &&
            (requested.name == "kotlin-stdlib-jdk7" ||
                requested.name == "kotlin-stdlib-jdk8")
        ) {
            useVersion("1.8.22")
            because("Align legacy Kotlin JDK stdlib modules with kotlin-stdlib 1.8.22")
        }
    }
}

dependencies {
    implementation("androidx.games:games-activity:4.4.2")
    implementation("androidx.core:core:1.16.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
}
