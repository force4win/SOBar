#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod config;
mod launcher;
mod native;
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    let config = match config::Config::load_or_create_default("config.json") {
        Ok(config) => config,
        Err(error) => {
            native::error(&format!("Error al cargar o crear config.json: {error}"));
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = ui::run(config) {
        native::error(&format!("No se pudo abrir SOBarCodex: {error}"));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

mod editor;
