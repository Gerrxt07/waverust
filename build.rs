fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    println!("cargo:rerun-if-changed=assets/waverust.ico");

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/waverust.ico")
        .set("ProductName", "WaveRust")
        .set("FileDescription", "WaveRust audio editor")
        .set("InternalName", "waverust")
        .set("OriginalFilename", "waverust.exe")
        .set("LegalCopyright", "WaveRust contributors");
    res.compile().expect("failed to compile Windows resources");
}
