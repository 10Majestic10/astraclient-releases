fn main() {
    // The white Astra star as the program icon in Explorer and the taskbar.
    println!("cargo:rerun-if-changed=astra.rc");
    println!("cargo:rerun-if-changed=../../assets/app/astra.ico");
    embed_resource::compile("astra.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("icon resource");
}
