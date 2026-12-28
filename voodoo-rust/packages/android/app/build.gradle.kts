plugins {
    id("com.android.application")
}

val voodooCompileSdk = providers.gradleProperty("VOODOO_COMPILE_SDK").orElse("36").get().toInt()
val voodooTargetSdk = providers.gradleProperty("VOODOO_TARGET_SDK").orElse("36").get().toInt()
val voodooApplicationId = providers.gradleProperty("VOODOO_APPLICATION_ID")
    .orElse("com.voodoo.rust.editor")
    .get()

android {
    namespace = "com.voodoo.rust.editor"
    compileSdk = voodooCompileSdk

    defaultConfig {
        applicationId = voodooApplicationId
        minSdk = 26
        targetSdk = voodooTargetSdk
        versionCode = 1
        versionName = "0.4.0"
        manifestPlaceholders["usesCleartextTraffic"] = "false"

        // Do not pin ABI filters here. cargo-ndk determines which native
        // libraries are present, and Gradle packages the available ABIs.
    }

    buildTypes {
        getByName("debug") {
            // Allow local ws:// signaling during development. Release builds
            // remain cleartext-disabled by default.
            manifestPlaceholders["usesCleartextTraffic"] = "true"
        }
    }

    sourceSets {
        getByName("main") {
            // Editor's native build writes directly into the package-root folder.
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

dependencies {
    // Must match the android-game-activity glue selected by winit /
    // android-activity 0.6. GameActivity supplies the Android launcher Activity.
    implementation("androidx.games:games-activity:4.4.2")

    // GameActivity exposes AndroidX Core window-insets interfaces in its
    // public API; declare Core directly so javac can resolve those types.
    implementation("androidx.core:core:1.16.0")

    // GameActivity derives from AppCompatActivity, but games-activity does not
    // declare AppCompat as a transitive dependency. Supply it explicitly.
    implementation("androidx.appcompat:appcompat:1.7.1")
}
