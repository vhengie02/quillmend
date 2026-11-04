//! Synthetic keyboard input via Win32 `SendInput`.

use std::{
    thread::sleep,
    time::{Duration, Instant},
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_HOME, VK_LWIN, VK_MENU,
    VK_RIGHT, VK_RWIN, VK_SHIFT,
};

const VK_C: VIRTUAL_KEY = VIRTUAL_KEY(0x43);
const VK_V: VIRTUAL_KEY = VIRTUAL_KEY(0x56);

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    // Navigation keys must be sent as extended keys, or with NumLock on
    // Windows treats them as numpad digits.
    if vk == VK_HOME || vk == VK_RIGHT {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

fn chord(modifier: VIRTUAL_KEY, vk: VIRTUAL_KEY) {
    send(&[key(modifier, false), key(vk, false), key(vk, true), key(modifier, true)]);
}

pub fn copy() {
    chord(VK_CONTROL, VK_C);
}

pub fn paste() {
    chord(VK_CONTROL, VK_V);
}

pub fn select_to_line_start() {
    chord(VK_SHIFT, VK_HOME);
}

pub fn collapse_selection_right() {
    send(&[key(VK_RIGHT, false), key(VK_RIGHT, true)]);
}

/// The hotkey's modifiers are usually still held when the handler fires.
/// Sending Ctrl+C while Alt is down would become Ctrl+Alt+C, so wait.
pub fn wait_for_modifiers_released(timeout: Duration) {
    let start = Instant::now();
    let modifiers = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN];
    while start.elapsed() < timeout {
        let held = modifiers
            .iter()
            .any(|vk| unsafe { GetAsyncKeyState(vk.0 as i32) } as u16 & 0x8000 != 0);
        if !held {
            return;
        }
        sleep(Duration::from_millis(10));
    }
}
