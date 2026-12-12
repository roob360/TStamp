fn main() {
    // Sematkan ikon ke TStamp.exe (hanya saat membangun di Windows).
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("icon.ico");
            if let Err(e) = res.compile() {
                println!("cargo:warning=ikon exe tidak disematkan: {e}");
            }
        }
    }
}
