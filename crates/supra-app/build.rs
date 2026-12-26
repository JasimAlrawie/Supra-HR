fn main() {
    // Windows icon + manifest (Per-Monitor DPI awareness) when building
    // on/for Windows. Failure here must not break the whole build.
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set_manifest_file("assets/supra.manifest");
        res.set("ProductName", "Supra HR");
        res.set("FileDescription", "Supra HR - Iraqi HR and Payroll");
        res.set("CompanyName", "Supra HR");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows resource compile failed: {e}");
        }
    }

    // Bundle ar/en gettext catalogs into the binary so language switching
    // works at runtime with no external files (select_bundled_translation).
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("../../translations");
    slint_build::compile_with_config("ui/app.slint", config)
        .expect("Slint UI compilation failed");
}
