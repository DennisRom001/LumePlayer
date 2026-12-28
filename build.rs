//! Icono y versión del ejecutable de Windows, y libmpv junto a él.

use std::path::{Path, PathBuf};

const LIBMPV: &str = "native/windows-x86_64/libmpv-2.dll";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icons/app/icon.ico");
    println!("cargo:rerun-if-changed={LIBMPV}");
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/icons/app/icon.ico")
            .set("ProductName", "Lume Player")
            .set("FileDescription", "Lume Player")
            .set("LegalCopyright", "Licencia MIT")
            .set_language(0x0C0A);
        if let Err(error) = resource.compile() {
            println!("cargo:warning=El ejecutable irá sin icono: {error}");
        }
        if let Err(error) = place_libmpv() {
            println!("cargo:warning=Falta libmpv ({error}): python packaging/libmpv.py");
        }
    }
}

/// `cargo run` la necesita junto al ejecutable. Un enlace evita repetir 126 MB por perfil.
#[cfg(windows)]
fn place_libmpv() -> std::io::Result<()> {
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    // OUT_DIR es target/<perfil>/build/<paquete>/out.
    let target = out
        .ancestors()
        .nth(3)
        .unwrap_or(Path::new("."))
        .join("libmpv-2.dll");
    std::fs::metadata(LIBMPV)?;
    let _ = std::fs::remove_file(&target);
    std::fs::hard_link(LIBMPV, &target).or_else(|_| std::fs::copy(LIBMPV, &target).map(drop))
}
