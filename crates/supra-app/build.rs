fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("../../translations")
        .with_style("fluent".into());

    slint_build::compile_with_config("ui/main.slint", config)
        .expect("Failed to compile Slint UI files");

    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=../../translations");
}
