fn main() {
    // 실행 파일의 속성에 적히는 버전이 package.json에 있다.
    println!("cargo:rerun-if-changed=../package.json");
    tauri_build::build()
}
