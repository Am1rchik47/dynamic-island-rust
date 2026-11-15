use std::path::{Path, PathBuf};

fn main() {
    // The MinGW toolchain cannot open paths with non-ASCII characters, and
    // this project lives in one ("Проект по умолчанию"): windres then fails
    // with "can't open icon file ... Invalid argument". The icon is copied
    // into the build output first, because that path is plain ASCII.
    let icon = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("icons")
        .join("icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let copy = out.join("atoll-icon.ico");
    std::fs::copy(&icon, &copy).expect("the icon could not be copied into the build output");

    let attributes = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new().window_icon_path(&copy));
    tauri_build::try_build(attributes).expect("the Tauri shell could not be prepared");
}
