#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    lume_player::platform::restrict_libraries();
    let file = std::env::args_os()
        .nth(1)
        .map(|file| std::path::absolute(&file).unwrap_or_else(|_| file.into()));
    lume_player::platform::leave_working_directory();
    lume_player::shell::run(file)
}
