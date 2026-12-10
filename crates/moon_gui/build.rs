//! Embed the icon and version information into the Windows executable, so Explorer, the task
//! bar and "Properties" show them. Other platforms take the window icon at run time instead.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
        && let Err(e) = embed()
    {
        // A missing resource compiler should not stop a build; the program works without it.
        println!("cargo:warning=no Windows resources embedded: {e}");
    }
}

fn embed() -> std::io::Result<()> {
    let icon = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icon.ico").canonicalize()?;
    winresource::WindowsResource::new()
        .set("ProductName", "moon_vfs")
        .set("FileDescription", env!("CARGO_PKG_DESCRIPTION"))
        .set("CompanyName", env!("CARGO_PKG_AUTHORS"))
        .set("LegalCopyright", concat!("Copyright (C) ", env!("CARGO_PKG_AUTHORS"), ", GPL-3.0-or-later"))
        .set_icon(&icon.to_string_lossy())
        .set_language(0x0409)
        .compile()
}
