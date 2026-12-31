plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// The release job passes -PappVersion=X.Y.Z from the tag android-vX.Y.Z.
val appVersion = providers.gradleProperty("appVersion").getOrElse("0.1.0")
// One APK for every phone and tablet; CI also makes an x86_64 one for its emulator.
val abis = providers.gradleProperty("abis").getOrElse("arm64-v8a,armeabi-v7a").split(",")
val keystore = System.getenv("DG_KEYSTORE")?.takeIf { it.isNotEmpty() }

android {
    namespace = "io.github.evilenor.dictagram"
    compileSdk = 35
    defaultConfig {
        applicationId = "io.github.evilenor.dictagram"
        minSdk = 21
        targetSdk = 35
        versionName = appVersion
        versionCode = appVersion.split(".").map { it.toInt() }.let { it[0] * 10_000 + it[1] * 100 + it[2] }
        ndk { abiFilters += abis }
    }
    signingConfigs {
        if (keystore != null) create("release") {
            storeFile = file(keystore)
            storeType = "pkcs12"
            storePassword = System.getenv("DG_KEYSTORE_PASS")
            keyAlias = "dictagram"
            keyPassword = System.getenv("DG_KEYSTORE_PASS")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // without the release key (pull requests, forks) the build is a throwaway one
            signingConfig = signingConfigs.getByName(if (keystore != null) "release" else "debug")
        }
    }
    packaging {
        jniLibs.useLegacyPackaging = true // compressed in the download
        resources.excludes += "kotlin/**"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
}

// Test only, never packaged: on the JVM, Android's org.json is just a stub.
dependencies {
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
