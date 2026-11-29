#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod animation;
mod audio;
mod keymap;
mod model;
mod network;
mod platform;
#[cfg(target_os = "macos")]
mod render;
#[cfg(target_os = "macos")]
mod ui;
mod updater;
#[cfg(target_os = "windows")]
mod win;

#[cfg(target_os = "macos")]
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();

    if args.get(1).is_some_and(|a| a == "--version" || a == "-V") {
        println!("OpenClack {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    #[cfg(target_os = "macos")]
    if args.get(1).is_some_and(|a| a == "--render-demo") {
        let dir = args
            .get(2)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("build/demo"));
        match ui::render_demo_assets(&dir) {
            Ok(()) => {
                println!(
                    "{}",
                    serde_json::json!({"ok": true, "dir": dir.to_string_lossy()})
                );
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("{}", serde_json::json!({"ok": false, "error": err}));
                return ExitCode::FAILURE;
            }
        }
    }

    if args.get(1).is_some_and(|a| a == "--render-preview") {
        let dir = args
            .get(2)
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("build/preview"));
        #[cfg(target_os = "macos")]
        let res = ui::render_preview_suite(&dir);
        #[cfg(target_os = "windows")]
        let res = win::render_preview_suite(&dir);
        match res {
            Ok(()) => {
                println!(
                    "{}",
                    serde_json::json!({"ok": true, "dir": dir.to_string_lossy()})
                );
                return ExitCode::SUCCESS;
            }
            Err(err) => {
                eprintln!("{}", serde_json::json!({"ok": false, "error": err}));
                return ExitCode::FAILURE;
            }
        }
    }

    if args.get(1).is_some_and(|a| a == "--import-cat") {
        let Some(src) = args.get(2) else {
            eprintln!(
                "{}",
                serde_json::json!({"applied": false, "error": "missing path or codex-pets id/url after --import-cat"})
            );
            return ExitCode::FAILURE;
        };
        let base = model::app_support_dir();
        let src_path = std::path::Path::new(src);
        let imported = if src_path.exists() {
            model::import_cat_from_path(&base, src_path)
        } else {
            model::import_codex_pet_from_input(src)
        };
        match imported {
            Ok(theme) => {
                let queued = model::queue_cat_activation(&base, &theme.id).is_ok();
                println!(
                    "{}",
                    serde_json::json!({
                        "applied": queued,
                        "id": theme.id,
                        "name": theme.name,
                        "layout": theme.sprite_layout,
                    })
                );
                return if queued {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            Err(err) => {
                eprintln!("{}", serde_json::json!({"applied": false, "error": err}));
                return ExitCode::FAILURE;
            }
        }
    }

    let open_settings = args.iter().any(|a| a == "--settings");
    #[cfg(target_os = "macos")]
    ui::run_app(open_settings);
    #[cfg(target_os = "windows")]
    win::run_app(open_settings);

    ExitCode::SUCCESS
}
