//! ForjIA Editor: a board that shows a game while agents make it with ForjIA and ForjIA Engine.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod canvas;
mod card;
mod editor;
mod outline;
mod play;
mod pointed;
mod question;
mod status;
mod strips;
mod team;
mod texts;
mod theme;
mod watch;
mod workspace;

#[cfg(test)]
mod window_tests;

use std::path::PathBuf;

use clap::Parser;
use eframe::egui;

use crate::editor::Editor;
use crate::texts::Language;

const FIRST_SIZE: [f32; 2] = [1440.0, 900.0];
const SMALLEST_SIZE: [f32; 2] = [900.0, 560.0];

#[derive(Parser)]
#[command(version, about)]
struct Options {
    /// Folder of a game made with ForjIA Engine, where its `game.yaml` is
    folder: Option<PathBuf>,
    /// Language of the window; the one of the system if it is left out
    #[arg(long, value_enum)]
    language: Option<Language>,
    /// The `forjia` command to ask for the stages of the game
    #[arg(long, default_value = "forjia")]
    forjia: PathBuf,
}

fn main() -> eframe::Result {
    let options = Options::parse();
    let window = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ForjIA Editor")
            .with_app_id("forjia-editor")
            .with_inner_size(FIRST_SIZE)
            .with_min_inner_size(SMALLEST_SIZE),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        "ForjIA Editor",
        window,
        Box::new(|creation| {
            theme::apply(&creation.egui_ctx);
            let texts = options.language.unwrap_or_else(Language::of_the_system).texts();
            let mut editor = Editor::new(options.forjia, texts);
            if let Some(folder) = options.folder {
                editor.open(&folder, &creation.egui_ctx);
            }
            Ok(Box::new(editor))
        }),
    )
}
