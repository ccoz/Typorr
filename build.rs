fn main() {
    println!("cargo:rerun-if-changed=assets/Typorr.ico");

    #[cfg(target_os = "windows")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/Typorr.ico");
            res.set("ProductName", "Typorr");
            res.set("FileDescription", "Typorr Markdown Editor");
            res.set("OriginalFilename", "Typorr.exe");
            res.compile().expect("failed to compile Windows icon resource");
        }
    }
}
