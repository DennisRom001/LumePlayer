mod http;
pub mod update;

/// Las DLL solo se buscan junto a la app y en Windows, nunca en la carpeta del video.
pub fn restrict_libraries() {
    #[cfg(windows)]
    // SAFETY: no recibe punteros.
    unsafe {
        use windows::Win32::System::LibraryLoader::{
            SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS,
        };
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
}

/// El Explorador abre la app en la carpeta del video; quedarse ahí también bloquearía un USB.
pub fn leave_working_directory() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = std::env::set_current_dir(dir);
        }
    }
}
