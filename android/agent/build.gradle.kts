// PC가 ADB로 휴대폰에 올려 app_process로 실행하는 도우미. 설치하는 앱이 아니다.
plugins {
    id("com.android.application")
}

android {
    namespace = "com.cloimism.shuung.agent"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.cloimism.shuung.agent"
        minSdk = 31
        targetSdk = 35
        versionCode = 1
        versionName = "1"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20240303")
}
