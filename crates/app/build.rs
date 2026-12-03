//! Puts the app icon inside `miktexit.exe`, so Explorer, the taskbar and
//! shortcuts show it. Nothing to do on other systems.

fn main() {
    println!("cargo:rerun-if-changed=../../installer/miktexit.ico");
    println!("cargo:rerun-if-changed=../../installer/appimage/miktexit.png");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../installer/miktexit.ico");
        // Without a resource compiler the program still builds, just
        // without its icon.
        if let Err(e) = resource.compile() {
            println!("cargo:warning=miktexit.exe gets no icon: {e}");
        }
    }
}
