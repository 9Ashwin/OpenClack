fn main() {
    #[cfg(all(target_os = "windows", target_env = "msvc"))]
    {
        println!("cargo:rerun-if-changed=assets/app-icon.ico");
        println!("cargo:rerun-if-changed=assets/app.manifest");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app-icon.ico");
        res.set_manifest_file("assets/app.manifest");
        res.set("ProductName", "OpenClack");
        res.set(
            "FileDescription",
            "OpenClack - Native Desktop Keyboard & Mouse Companion",
        );
        res.set("LegalCopyright", "MIT License");
        res.compile().expect("compile Windows resources");
    }
}
