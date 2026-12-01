// File: SonicDeckPro/src-tauri/src/main.rs

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod commands;
mod hotkeys;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use audio::engine::AudioEngine;
use hotkeys::spawn_global_hotkey_listener;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

pub static FORCE_EXIT: AtomicBool = AtomicBool::new(false);

pub fn restore_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_skip_taskbar(false);
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn main() {
    let audio_engine = AudioEngine::new();
    spawn_global_hotkey_listener(audio_engine.clone());

    let engine_for_setup = audio_engine.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(audio_engine)
        .setup(move |app| {
            // Explicitly apply studio RGBA icon to the main window & Windows Taskbar
            if let Some(win) = app.get_webview_window("main") {
                let (rgba, w, h) = generate_runtime_icon_rgba(64);
                let _ = win.set_icon(Image::new_owned(rgba, w, h));
            }

            // Build Windows System Tray Icon & Context Menu
            let open_item =
                MenuItem::with_id(app, "open", "Buka SonicDeck Pro", true, None::<&str>)?;
            let panic_item = MenuItem::with_id(
                app,
                "panic",
                "Panic Stop (Hentikan Semua Pad)",
                true,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item =
                MenuItem::with_id(app, "quit", "Keluar Total (Close App)", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&open_item, &panic_item, &sep, &quit_item])?;

            let (tray_rgba, tray_w, tray_h) = generate_runtime_icon_rgba(32);
            let _tray = TrayIconBuilder::with_id("sonicdeck-tray")
                .icon(Image::new_owned(tray_rgba, tray_w, tray_h))
                .tooltip("SonicDeck Pro — Voice Changer & Soundboard")
                .menu(&tray_menu)
                .menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        restore_main_window(app);
                    }
                    "panic" => {
                        if let Some(engine) = app.try_state::<Arc<AudioEngine>>() {
                            engine.stop_all_pads();
                        }
                    }
                    "quit" => {
                        FORCE_EXIT.store(true, Ordering::SeqCst);
                        if let Some(engine) = app.try_state::<Arc<AudioEngine>>() {
                            engine.stop_all_pads();
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        restore_main_window(tray.app_handle());
                    }
                    _ => {}
                })
                .build(app)?;

            // Safety failsafe: guarantee main window reveals first and splashscreen closes cleanly
            let app_handle_timer = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(6500));
                restore_main_window(&app_handle_timer);
                std::thread::sleep(std::time::Duration::from_millis(100));
                if let Some(splash) = app_handle_timer.get_webview_window("splashscreen") {
                    let _ = splash.close();
                }
            });

            engine_for_setup.spawn_telemetry_emitter(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if !FORCE_EXIT.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = window.set_skip_taskbar(false);
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                        let _ = window.emit("request-close-dialog", ());
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_audio_devices,
            commands::set_audio_devices,
            commands::update_mixer_state,
            commands::set_voice_fx,
            commands::load_pad_audio,
            commands::trigger_pad,
            commands::stop_pad,
            commands::stop_all_pads,
            commands::update_pad_metadata,
            commands::clear_pad,
            commands::search_myinstants,
            commands::download_and_assign_myinstant,
            commands::save_app_profile,
            commands::load_app_profile,
            commands::show_splashscreen,
            commands::close_splashscreen,
            commands::minimize_to_tray,
            commands::exit_app,
        ])
        .run(tauri::generate_context!())
        .expect("Fatal error while running SonicDeck Pro");
}

fn generate_runtime_icon_rgba(size: u32) -> (Vec<u8>, u32, u32) {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let s = size as f32;
    let half = s * 0.5;
    let radius = s * 0.22;
    let box_half = s * 0.44;
    let bar_heights = [0.34_f32, 0.62, 0.86, 0.56, 0.38];

    for y in 0..size {
        let py = (y as f32 + 0.5) - half;
        for x in 0..size {
            let px = (x as f32 + 0.5) - half;
            let qx = px.abs() - (box_half - radius);
            let qy = py.abs() - (box_half - radius);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let inside = qx.max(qy).min(0.0);
            let sdf = outside + inside - radius;

            if sdf > 1.0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            let alpha = ((1.0 - sdf).clamp(0.0, 1.0) * 255.0) as u8;
            let t_diag = ((x as f32 + y as f32) / (2.0 * s)).clamp(0.0, 1.0);
            let mut r = 13.0 + t_diag * 14.0;
            let mut g = 16.0 + t_diag * 20.0;
            let mut b = 22.0 + t_diag * 26.0;

            if sdf > -s * 0.035 {
                let rim = 1.0 - (sdf.abs() / (s * 0.035)).clamp(0.0, 1.0);
                r += rim * 16.0;
                g += rim * 180.0;
                b += rim * 165.0;
            }

            let nx = (x as f32 + 0.5) / s;
            let ny = ((y as f32 + 0.5) - half).abs() / (s * 0.32);
            for (idx, &bh) in bar_heights.iter().enumerate() {
                let bar_center = 0.26 + idx as f32 * 0.12;
                if (nx - bar_center).abs() <= 0.036 && ny <= bh {
                    let bt = idx as f32 / 4.0;
                    r = 16.0 * (1.0 - bt) + 6.0 * bt;
                    g = 185.0 * (1.0 - bt) + 182.0 * bt;
                    b = 129.0 * (1.0 - bt) + 212.0 * bt;
                }
            }

            rgba.extend_from_slice(&[
                r.clamp(0.0, 255.0) as u8,
                g.clamp(0.0, 255.0) as u8,
                b.clamp(0.0, 255.0) as u8,
                alpha,
            ]);
        }
    }

    (rgba, size, size)
}