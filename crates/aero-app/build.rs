// Gives Aero.exe its icon (Explorer, the Start menu, the taskbar) and its Windows manifest.
fn main() {
    println!("cargo:rerun-if-changed=assets/aero.rc");
    println!("cargo:rerun-if-changed=assets/aero.ico");
    println!("cargo:rerun-if-changed=assets/aero.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        #[cfg(windows)]
        embed_resource::compile("assets/aero.rc", embed_resource::NONE).manifest_optional().unwrap();
    }
}
