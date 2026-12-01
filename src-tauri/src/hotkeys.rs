// File: SonicDeckPro/src-tauri/src/hotkeys.rs

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};

use crate::audio::engine::AudioEngine;

static GLOBAL_ENGINE: OnceLock<Arc<AudioEngine>> = OnceLock::new();
static LAST_HELD_VK: AtomicU32 = AtomicU32::new(0);

pub fn spawn_global_hotkey_listener(engine: Arc<AudioEngine>) {
    let _ = GLOBAL_ENGINE.set(engine.clone());

    #[cfg(windows)]
    {
        std::thread::spawn(move || unsafe {
            use windows::Win32::Foundation::{HINSTANCE, HWND};
            use windows::Win32::UI::WindowsAndMessaging::{
                GetMessageW, SetWindowsHookExW, MSG, WH_KEYBOARD_LL,
            };

            let _hook = SetWindowsHookExW(
                WH_KEYBOARD_LL,
                Some(win32_ll_keyboard_proc),
                HINSTANCE::default(),
                0,
            );

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {}
        });
    }

    #[cfg(not(windows))]
    {
        use rdev::{listen, Event, EventType, Key};
        std::thread::spawn(move || {
            let mut ctrl_down = false;
            let mut alt_down = false;
            let mut shift_down = false;

            let callback = move |event: Event| match event.event_type {
                EventType::KeyPress(key) => match key {
                    Key::ControlLeft | Key::ControlRight => ctrl_down = true,
                    Key::Alt | Key::AltGr => alt_down = true,
                    Key::ShiftLeft | Key::ShiftRight => shift_down = true,
                    other => {
                        if let Some(key_name) = format_rdev_key(other) {
                            let mut parts = Vec::with_capacity(4);
                            if ctrl_down {
                                parts.push("Ctrl");
                            }
                            if alt_down {
                                parts.push("Alt");
                            }
                            if shift_down {
                                parts.push("Shift");
                            }
                            parts.push(&key_name);
                            engine.trigger_by_hotkey(&parts.join("+"));
                        }
                    }
                },
                EventType::KeyRelease(key) => match key {
                    Key::ControlLeft | Key::ControlRight => ctrl_down = false,
                    Key::Alt | Key::AltGr => alt_down = false,
                    Key::ShiftLeft | Key::ShiftRight => shift_down = false,
                    _ => {}
                },
                _ => {}
            };

            let _ = listen(callback);
        });
    }
}

#[cfg(windows)]
unsafe extern "system" fn win32_ll_keyboard_proc(
    code: i32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, HHOOK, KBDLLHOOKSTRUCT, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    if code >= 0 {
        let msg = wparam.0 as u32;
        let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
        let vk = kb.vkCode;
        let is_extended = (kb.flags.0 & 0x01) != 0;

        if msg == WM_KEYUP || msg == WM_SYSKEYUP {
            if LAST_HELD_VK.load(Ordering::Relaxed) == vk {
                LAST_HELD_VK.store(0, Ordering::Relaxed);
            }
        } else if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
            // Ignore modifier-only presses
            let is_modifier = matches!(vk, 0x10 | 0x11 | 0x12 | 0xA0..=0xA5 | 0x5B | 0x5C);
            if !is_modifier && LAST_HELD_VK.swap(vk, Ordering::Relaxed) != vk {
                if let Some(key_name) = format_win32_vk(vk, is_extended) {
                    let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                    let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
                    let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;

                    let mut parts = Vec::with_capacity(4);
                    if ctrl {
                        parts.push("Ctrl");
                    }
                    if alt {
                        parts.push("Alt");
                    }
                    if shift {
                        parts.push("Shift");
                    }
                    parts.push(&key_name);
                    let combo = parts.join("+");

                    if let Some(engine) = GLOBAL_ENGINE.get() {
                        engine.trigger_by_hotkey(&combo);
                    }
                }
            }
        }
    }

    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

#[cfg(windows)]
fn format_win32_vk(vk: u32, is_extended: bool) -> Option<String> {
    let s = match vk {
        0x30 => "0",
        0x31 => "1",
        0x32 => "2",
        0x33 => "3",
        0x34 => "4",
        0x35 => "5",
        0x36 => "6",
        0x37 => "7",
        0x38 => "8",
        0x39 => "9",
        0x41 => "A",
        0x42 => "B",
        0x43 => "C",
        0x44 => "D",
        0x45 => "E",
        0x46 => "F",
        0x47 => "G",
        0x48 => "H",
        0x49 => "I",
        0x4A => "J",
        0x4B => "K",
        0x4C => "L",
        0x4D => "M",
        0x4E => "N",
        0x4F => "O",
        0x50 => "P",
        0x51 => "Q",
        0x52 => "R",
        0x53 => "S",
        0x54 => "T",
        0x55 => "U",
        0x56 => "V",
        0x57 => "W",
        0x58 => "X",
        0x59 => "Y",
        0x5A => "Z",
        0x60 => "Numpad0",
        0x61 => "Numpad1",
        0x62 => "Numpad2",
        0x63 => "Numpad3",
        0x64 => "Numpad4",
        0x65 => "Numpad5",
        0x66 => "Numpad6",
        0x67 => "Numpad7",
        0x68 => "Numpad8",
        0x69 => "Numpad9",
        0x6A => "NumpadMultiply",
        0x6B => "NumpadAdd",
        0x6D => "NumpadSubtract",
        0x6E => "NumpadDecimal",
        0x6F => "NumpadDivide",
        // Handle Numpad keys even when NumLock is OFF (non-extended navigation VKs)
        0x2D => if is_extended { "Insert" } else { "Numpad0" },
        0x23 => if is_extended { "End" } else { "Numpad1" },
        0x28 => if is_extended { "ArrowDown" } else { "Numpad2" },
        0x22 => if is_extended { "PageDown" } else { "Numpad3" },
        0x25 => if is_extended { "ArrowLeft" } else { "Numpad4" },
        0x0C => "Numpad5",
        0x27 => if is_extended { "ArrowRight" } else { "Numpad6" },
        0x24 => if is_extended { "Home" } else { "Numpad7" },
        0x26 => if is_extended { "ArrowUp" } else { "Numpad8" },
        0x21 => if is_extended { "PageUp" } else { "Numpad9" },
        0x2E => if is_extended { "Delete" } else { "NumpadDecimal" },
        0x70 => "F1",
        0x71 => "F2",
        0x72 => "F3",
        0x73 => "F4",
        0x74 => "F5",
        0x75 => "F6",
        0x76 => "F7",
        0x77 => "F8",
        0x78 => "F9",
        0x79 => "F10",
        0x7A => "F11",
        0x7B => "F12",
        0x20 => "Space",
        0x09 => "Tab",
        0x0D => "Enter",
        0x08 => "Backspace",
        0x1B => "Escape",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => return None,
    };
    Some(s.to_string())
}

#[cfg(not(windows))]
fn format_rdev_key(key: rdev::Key) -> Option<String> {
    use rdev::Key;
    let s = match key {
        Key::Kp0 => "Numpad0",
        Key::Kp1 => "Numpad1",
        Key::Kp2 => "Numpad2",
        Key::Kp3 => "Numpad3",
        Key::Kp4 => "Numpad4",
        Key::Kp5 => "Numpad5",
        Key::Kp6 => "Numpad6",
        Key::Kp7 => "Numpad7",
        Key::Kp8 => "Numpad8",
        Key::Kp9 => "Numpad9",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        Key::Space => "Space",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::KeyA => "A",
        Key::KeyB => "B",
        Key::KeyC => "C",
        Key::KeyD => "D",
        Key::KeyE => "E",
        Key::KeyF => "F",
        Key::KeyG => "G",
        Key::KeyH => "H",
        Key::KeyI => "I",
        Key::KeyJ => "J",
        Key::KeyK => "K",
        Key::KeyL => "L",
        Key::KeyM => "M",
        Key::KeyN => "N",
        Key::KeyO => "O",
        Key::KeyP => "P",
        Key::KeyQ => "Q",
        Key::KeyR => "R",
        Key::KeyS => "S",
        Key::KeyT => "T",
        Key::KeyU => "U",
        Key::KeyV => "V",
        Key::KeyW => "W",
        Key::KeyX => "X",
        Key::KeyY => "Y",
        Key::KeyZ => "Z",
        _ => return None,
    };
    Some(s.to_string())
}