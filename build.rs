fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("Assets/Icons/apps.ico");
        res.set("ProductName", "Launcher");
        res.set("FileDescription", "Launcher");
        res.set("OriginalFilename", "Launcher.exe");
        res.set("FileVersion", "5.1.0.0");
        res.set("ProductVersion", "5.1.0");
        res.compile().expect("Failed to compile Windows resources");

        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
            && let Ok(out_dir) = std::env::var("OUT_DIR")
        {
            let res_obj = std::path::Path::new(&out_dir).join("resource.o");
            if res_obj.exists() {
                println!("cargo:rustc-link-arg-bin=Launcher={}", res_obj.display());
            }
        }
    }
}
