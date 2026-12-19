#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod config;
mod icon;
mod launcher;
mod native;
mod theme;
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    if !native::claim_instance() {
        return ExitCode::SUCCESS;
    }
    let config = match config::Config::load_or_create_default(config::path()) {
        Ok(config) => config,
        Err(error) => {
            native::error(&format!(
                "Error al cargar o crear {}: {error}",
                config::path().display()
            ));
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = ui::run(config) {
        native::error(&format!("No se pudo abrir SOBar: {error}"));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

mod editor;
