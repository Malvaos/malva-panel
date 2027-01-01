use std::collections::HashMap;
use std::path::PathBuf;

// `@malva/...` in the .slint files is the Malva kit, vendored in vendor/Malva-ui-toolkit/slint.
fn main() {
    let mut libraries = HashMap::new();
    libraries.insert(
        "malva".to_string(),
        PathBuf::from("vendor/Malva-ui-toolkit/slint"),
    );
    let config = slint_build::CompilerConfiguration::new().with_library_paths(libraries);
    slint_build::compile_with_config("ui/panel.slint", config)
        .expect("failed to compile ui/panel.slint");
    println!("cargo:rerun-if-changed=vendor/Malva-ui-toolkit");
    println!("cargo:rerun-if-changed=ui");
}
