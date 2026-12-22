// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    // Claude Code starts the app this way to use the AI helper's tools.
    if let Some(code) = flows::run_helper_tools() {
        std::process::exit(code);
    }
    disksweep::ui::run()
}
