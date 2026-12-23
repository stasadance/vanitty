//! Gives `vanitty.exe` its icon and version details. GPUI brings the manifest
//! and shows the icon with resource id 1.

fn main() {
    println!("cargo::rerun-if-changed=../../packaging/icons/icon.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon_with_id("../../packaging/icons/icon.ico", "1")
        .set("ProductName", "Vanitty")
        .set("FileDescription", "Vanitty")
        .compile()
        .expect("the Windows resource compiler failed");
}
