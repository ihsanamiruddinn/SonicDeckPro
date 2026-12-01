// File: SonicDeckPro/src-tauri/src/commands.rs

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use crate::audio::engine::{AudioEngine, AudioSystemDevices};
use crate::audio::soundboard::decode_and_resample_audio;
use crate::audio::{MixerConfig, SoundPad, VoiceFxConfig};
use crate::{restore_main_window, FORCE_EXIT};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAppProfile {
    pub selected_input_id: String,
    pub selected_virtual_output_id: String,
    pub selected_monitor_output_id: String,
    pub mixer: MixerConfig,
    pub fx: VoiceFxConfig,
    pub pads: Vec<SoundPad>,
}

fn profile_file_path(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_config_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("SonicDeckPro"));
    let _ = std::fs::create_dir_all(&dir);
    dir.join("sonicdeck_profile.json")
}

#[tauri::command]
pub fn save_app_profile(app: AppHandle, profile: SavedAppProfile) -> Result<(), String> {
    let path = profile_file_path(&app);
    let json = serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn load_app_profile(
    app: AppHandle,
    engine: State<'_, Arc<AudioEngine>>,
) -> Result<Option<SavedAppProfile>, String> {
    let path = profile_file_path(&app);
    if !path.exists() {
        return Ok(None);
    }

    let raw = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut profile: SavedAppProfile = serde_json::from_str(&raw).map_err(|e| e.to_string())?;

    engine.update_mixer(&profile.mixer);
    engine.update_fx(&profile.fx);
    let _ = engine.reroute_devices(
        profile.selected_input_id.clone(),
        profile.selected_virtual_output_id.clone(),
        profile.selected_monitor_output_id.clone(),
        0,
    );

    // Reload every saved soundboard audio file back into 48kHz RAM
    for pad in &mut profile.pads {
        engine.update_pad_metadata(pad.clone());
        if let Some(ref fpath) = pad.file_path {
            if std::path::Path::new(fpath).exists() {
                let p_clone = fpath.clone();
                if let Ok(Ok(clip)) =
                    tokio::task::spawn_blocking(move || decode_and_resample_audio(&p_clone)).await
                {
                    pad.duration_sec = clip.duration_sec;
                    pad.waveform_peaks = clip.waveform_peaks.clone();
                    engine.store_loaded_clip(pad.slot, fpath.clone(), Arc::new(clip));
                }
            } else {
                pad.file_path = None;
                pad.duration_sec = 0.0;
            }
        }
    }

    Ok(Some(profile))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedPadResponse {
    pub duration_sec: f32,
    pub waveform_peaks: Vec<f32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MyInstantItem {
    pub id: String,
    pub title: String,
    pub mp3_url: String,
    pub color: String,
}

#[tauri::command]
pub fn get_audio_devices(engine: State<'_, Arc<AudioEngine>>) -> AudioSystemDevices {
    engine.enumerate_devices()
}

#[tauri::command]
pub fn set_audio_devices(
    engine: State<'_, Arc<AudioEngine>>,
    input_id: String,
    virtual_output_id: String,
    monitor_output_id: String,
    loopback_pid: u32,
) -> Result<(), String> {
    engine
        .reroute_devices(
            input_id,
            virtual_output_id,
            monitor_output_id,
            loopback_pid,
        )
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_mixer_state(engine: State<'_, Arc<AudioEngine>>, config: MixerConfig) {
    engine.update_mixer(&config);
}

#[tauri::command]
pub fn set_voice_fx(engine: State<'_, Arc<AudioEngine>>, config: VoiceFxConfig) {
    engine.update_fx(&config);
}

#[tauri::command]
pub async fn load_pad_audio(
    engine: State<'_, Arc<AudioEngine>>,
    slot: usize,
    file_path: String,
) -> Result<LoadedPadResponse, String> {
    let path_clone = file_path.clone();
    let clip = tokio::task::spawn_blocking(move || decode_and_resample_audio(&path_clone))
        .await
        .map_err(|e| format!("Decode worker panicked: {}", e))?
        .map_err(|e| e.to_string())?;

    let resp = LoadedPadResponse {
        duration_sec: clip.duration_sec,
        waveform_peaks: clip.waveform_peaks.clone(),
    };

    engine.store_loaded_clip(slot, file_path, Arc::new(clip));
    Ok(resp)
}

#[tauri::command]
pub fn trigger_pad(engine: State<'_, Arc<AudioEngine>>, slot: usize) -> Result<(), String> {
    engine.trigger_pad(slot).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn stop_pad(engine: State<'_, Arc<AudioEngine>>, slot: usize) {
    engine.stop_pad(slot);
}

#[tauri::command]
pub fn stop_all_pads(engine: State<'_, Arc<AudioEngine>>) {
    engine.stop_all_pads();
}

#[tauri::command]
pub fn update_pad_metadata(engine: State<'_, Arc<AudioEngine>>, pad: SoundPad) {
    engine.update_pad_metadata(pad);
}

#[tauri::command]
pub fn clear_pad(engine: State<'_, Arc<AudioEngine>>, slot: usize) {
    engine.clear_pad(slot);
}

/// Fetches trending or searched sounds from https://www.myinstants.com/en/index/id/
#[tauri::command]
pub async fn search_myinstants(query: String) -> Result<Vec<MyInstantItem>, String> {
    let trimmed = query.trim();
    let url = if trimmed.is_empty() {
        "https://www.myinstants.com/en/index/id/".to_string()
    } else {
        let encoded: String = trimmed
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                    (b as char).to_string()
                }
                b' ' => "+".to_string(),
                _ => format!("%{:02X}", b),
            })
            .collect();
        format!("https://www.myinstants.com/en/search/?name={}", encoded)
    };

    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;

    let html = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Gagal menghubungi MyInstants: {}", e))?
        .text()
        .await
        .map_err(|e| format!("Gagal membaca halaman MyInstants: {}", e))?;

    let re_btn = Regex::new(
        r#"onclick="play\('([^']+\.mp3)'[^"]*\)"[^>]*title="Play ([^"]+) sound""#,
    )
    .map_err(|e| e.to_string())?;

    let palette = ["#10B981", "#06B6D4", "#8B5CF6", "#EC4899", "#F59E0B", "#EF4444"];
    let mut seen = HashSet::new();
    let mut items = Vec::new();

    for (idx, cap) in re_btn.captures_iter(&html).enumerate() {
        let rel_mp3 = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        let raw_title = cap.get(2).map(|m| m.as_str()).unwrap_or("Sound");
        if rel_mp3.is_empty() || !seen.insert(rel_mp3.to_string()) {
            continue;
        }

        let full_mp3 = if rel_mp3.starts_with("http") {
            rel_mp3.to_string()
        } else {
            format!("https://www.myinstants.com{}", rel_mp3)
        };

        let clean_title = raw_title
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&");

        items.push(MyInstantItem {
            id: format!("mi-{}", idx),
            title: clean_title,
            mp3_url: full_mp3,
            color: palette[idx % palette.len()].to_string(),
        });

        if items.len() >= 48 {
            break;
        }
    }

    Ok(items)
}

/// Downloads an MP3 from MyInstants into local app cache, decodes to 48kHz RAM, and assigns it to `slot`
#[tauri::command]
pub async fn download_and_assign_myinstant(
    app: AppHandle,
    engine: State<'_, Arc<AudioEngine>>,
    slot: usize,
    title: String,
    mp3_url: String,
) -> Result<(String, LoadedPadResponse), String> {
    let cache_dir = app
        .path()
        .app_cache_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("sonicdeck_myinstants");
    std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

    let safe_name: String = title
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(40)
        .collect();
    let file_path = cache_dir.join(format!("{}_{}.mp3", safe_name, slot));
    let file_path_str = file_path.to_string_lossy().to_string();

    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let bytes = client
        .get(&mp3_url)
        .send()
        .await
        .map_err(|e| format!("Gagal mengunduh audio MyInstants: {}", e))?
        .bytes()
        .await
        .map_err(|e| format!("Gagal membaca stream MP3: {}", e))?;

    std::fs::write(&file_path, &bytes)
        .map_err(|e| format!("Gagal menyimpan cache MP3: {}", e))?;

    let decode_path = file_path_str.clone();
    let clip = tokio::task::spawn_blocking(move || decode_and_resample_audio(&decode_path))
        .await
        .map_err(|e| format!("Decode worker error: {}", e))?
        .map_err(|e| e.to_string())?;

    let resp = LoadedPadResponse {
        duration_sec: clip.duration_sec,
        waveform_peaks: clip.waveform_peaks.clone(),
    };

    engine.store_loaded_clip(slot, file_path_str.clone(), Arc::new(clip));
    Ok((file_path_str, resp))
}

/// Reveals the splashscreen window once its HTML/CSS has finished its first paint
#[tauri::command]
pub fn show_splashscreen(app: AppHandle) {
    if let Some(splash) = app.get_webview_window("splashscreen") {
        let _ = splash.center();
        let _ = splash.show();
    }
}

/// Reveals the main studio window first so Windows DWM composites it underneath,
/// then closes the splashscreen for a zero-delay visual handoff
#[tauri::command]
pub fn close_splashscreen(app: AppHandle) {
    restore_main_window(&app);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(95));
        if let Some(splash) = app.get_webview_window("splashscreen") {
            let _ = splash.close();
        }
    });
}

/// Hides the main window and removes it from the Windows Taskbar while keeping audio active in the System Tray
#[tauri::command]
pub fn minimize_to_tray(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_skip_taskbar(true);
        let _ = win.hide();
    }
}

/// Completely stops the audio engine and exits SonicDeck Pro
#[tauri::command]
pub fn exit_app(app: AppHandle, engine: State<'_, Arc<AudioEngine>>) {
    FORCE_EXIT.store(true, Ordering::SeqCst);
    engine.stop_all_pads();
    app.exit(0);
}