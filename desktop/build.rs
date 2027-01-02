//! Embeds the application icon in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../packaging/windows/pomosprig.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("../packaging/windows/pomosprig.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
