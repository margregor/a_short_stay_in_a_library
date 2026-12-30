use bevy::prelude::*;
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

#[cfg(not(target_arch = "wasm32"))]
const SETTINGS_FILE_PATH: &str = "settings.json";
#[cfg(target_arch = "wasm32")]
const WASM_SETTINGS_KEY: &str = "ssil_settings_v2";
#[cfg(target_arch = "wasm32")]
const WASM_SETTINGS_KEY_V1: &str = "ssil_settings_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlAction {
    MoveForward,
    MoveBackward,
    MoveLeft,
    MoveRight,
    Jump,
    SprintDive,
    Interact,
    TakeBook,
    Journal,
    Pause,
}

impl ControlAction {
    pub const ALL: [ControlAction; 10] = [
        ControlAction::MoveForward,
        ControlAction::MoveBackward,
        ControlAction::MoveLeft,
        ControlAction::MoveRight,
        ControlAction::Jump,
        ControlAction::SprintDive,
        ControlAction::Interact,
        ControlAction::TakeBook,
        ControlAction::Journal,
        ControlAction::Pause,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ControlAction::MoveForward => "Move Forward",
            ControlAction::MoveBackward => "Move Backward",
            ControlAction::MoveLeft => "Move Left",
            ControlAction::MoveRight => "Move Right",
            ControlAction::Jump => "Jump",
            ControlAction::SprintDive => "Run / Dive",
            ControlAction::Interact => "Interact / Open / Close",
            ControlAction::TakeBook => "Take / Return Book",
            ControlAction::Journal => "Life Story & Satchel",
            ControlAction::Pause => "Pause Menu",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBindings {
    pub move_forward: KeyCode,
    pub move_backward: KeyCode,
    pub move_left: KeyCode,
    pub move_right: KeyCode,
    pub jump: KeyCode,
    pub sprint_dive: KeyCode,
    pub interact: KeyCode,
    pub take_book: KeyCode,
    pub journal: KeyCode,
    pub pause: KeyCode,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            move_forward: KeyCode::KeyW,
            move_backward: KeyCode::KeyS,
            move_left: KeyCode::KeyA,
            move_right: KeyCode::KeyD,
            jump: KeyCode::Space,
            sprint_dive: KeyCode::ShiftLeft,
            interact: KeyCode::KeyE,
            take_book: KeyCode::KeyT,
            journal: KeyCode::KeyJ,
            #[cfg(not(target_arch = "wasm32"))]
            pause: KeyCode::Escape,
            #[cfg(target_arch = "wasm32")]
            pause: KeyCode::KeyP,
        }
    }
}

impl KeyBindings {
    pub fn get(&self, action: ControlAction) -> KeyCode {
        match action {
            ControlAction::MoveForward => self.move_forward,
            ControlAction::MoveBackward => self.move_backward,
            ControlAction::MoveLeft => self.move_left,
            ControlAction::MoveRight => self.move_right,
            ControlAction::Jump => self.jump,
            ControlAction::SprintDive => self.sprint_dive,
            ControlAction::Interact => self.interact,
            ControlAction::TakeBook => self.take_book,
            ControlAction::Journal => self.journal,
            ControlAction::Pause => self.pause,
        }
    }

    pub fn set(&mut self, action: ControlAction, key: KeyCode) {
        match action {
            ControlAction::MoveForward => self.move_forward = key,
            ControlAction::MoveBackward => self.move_backward = key,
            ControlAction::MoveLeft => self.move_left = key,
            ControlAction::MoveRight => self.move_right = key,
            ControlAction::Jump => self.jump = key,
            ControlAction::SprintDive => self.sprint_dive = key,
            ControlAction::Interact => self.interact = key,
            ControlAction::TakeBook => self.take_book = key,
            ControlAction::Journal => self.journal = key,
            ControlAction::Pause => self.pause = key,
        }
    }
}

#[derive(Resource, Debug, Clone)]
pub struct UserSettings {
    pub show_fps: bool,
    pub keys: KeyBindings,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            show_fps: false,
            keys: KeyBindings::default(),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SettingsDisk {
    show_fps: bool,
    move_forward: String,
    move_backward: String,
    move_left: String,
    move_right: String,
    jump: String,
    sprint_dive: String,
    interact: String,
    take_book: String,
    journal: String,
    pause: String,
}

impl UserSettings {
    pub fn load() -> Self {
        let raw = {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if !Path::new(SETTINGS_FILE_PATH).exists() {
                    return Self::default();
                }
                let Ok(s) = fs::read_to_string(SETTINGS_FILE_PATH) else {
                    return Self::default();
                };
                s
            }
            #[cfg(target_arch = "wasm32")]
            {
                let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
                if let Some(s) = storage
                    .as_ref()
                    .and_then(|st| st.get_item(WASM_SETTINGS_KEY).ok().flatten())
                {
                    s
                } else if let Some(v1) = storage
                    .as_ref()
                    .and_then(|st| st.get_item(WASM_SETTINGS_KEY_V1).ok().flatten())
                {
                    if let Ok(mut d) = serde_json::from_str::<SettingsDisk>(&v1) {
                        if d.pause == "Esc" {
                            d.pause = key_to_name(KeyBindings::default().pause).to_string();
                        }
                        if let Ok(migrated) = serde_json::to_string_pretty(&d) {
                            if let Some(st) = storage.as_ref() {
                                let _ = st.set_item(WASM_SETTINGS_KEY, &migrated);
                            }
                            migrated
                        } else {
                            v1
                        }
                    } else {
                        return Self::default();
                    }
                } else {
                    return Self::default();
                }
            }
        };
        let Ok(d) = serde_json::from_str::<SettingsDisk>(&raw) else {
            return Self::default();
        };
        let def = KeyBindings::default();
        Self {
            show_fps: d.show_fps,
            keys: KeyBindings {
                move_forward: name_to_key(&d.move_forward).unwrap_or(def.move_forward),
                move_backward: name_to_key(&d.move_backward).unwrap_or(def.move_backward),
                move_left: name_to_key(&d.move_left).unwrap_or(def.move_left),
                move_right: name_to_key(&d.move_right).unwrap_or(def.move_right),
                jump: name_to_key(&d.jump).unwrap_or(def.jump),
                sprint_dive: name_to_key(&d.sprint_dive).unwrap_or(def.sprint_dive),
                interact: name_to_key(&d.interact).unwrap_or(def.interact),
                take_book: name_to_key(&d.take_book).unwrap_or(def.take_book),
                journal: name_to_key(&d.journal).unwrap_or(def.journal),
                pause: name_to_key(&d.pause).unwrap_or(def.pause),
            },
        }
    }

    pub fn save(&self) {
        let d = SettingsDisk {
            show_fps: self.show_fps,
            move_forward: key_to_name(self.keys.move_forward).to_string(),
            move_backward: key_to_name(self.keys.move_backward).to_string(),
            move_left: key_to_name(self.keys.move_left).to_string(),
            move_right: key_to_name(self.keys.move_right).to_string(),
            jump: key_to_name(self.keys.jump).to_string(),
            sprint_dive: key_to_name(self.keys.sprint_dive).to_string(),
            interact: key_to_name(self.keys.interact).to_string(),
            take_book: key_to_name(self.keys.take_book).to_string(),
            journal: key_to_name(self.keys.journal).to_string(),
            pause: key_to_name(self.keys.pause).to_string(),
        };
        if let Ok(json) = serde_json::to_string_pretty(&d) {
            #[cfg(not(target_arch = "wasm32"))]
            {
                let _ = fs::write(SETTINGS_FILE_PATH, json);
            }
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(storage) =
                    web_sys::window().and_then(|w| w.local_storage().ok().flatten())
                {
                    let _ = storage.set_item(WASM_SETTINGS_KEY, &json);
                }
            }
        }
    }
}

/// All bindable physical keys supported for rebinding and display.
pub const BINDABLE_KEYS: &[(KeyCode, &str)] = &[
    (KeyCode::KeyA, "A"),
    (KeyCode::KeyB, "B"),
    (KeyCode::KeyC, "C"),
    (KeyCode::KeyD, "D"),
    (KeyCode::KeyE, "E"),
    (KeyCode::KeyF, "F"),
    (KeyCode::KeyG, "G"),
    (KeyCode::KeyH, "H"),
    (KeyCode::KeyI, "I"),
    (KeyCode::KeyJ, "J"),
    (KeyCode::KeyK, "K"),
    (KeyCode::KeyL, "L"),
    (KeyCode::KeyM, "M"),
    (KeyCode::KeyN, "N"),
    (KeyCode::KeyO, "O"),
    (KeyCode::KeyP, "P"),
    (KeyCode::KeyQ, "Q"),
    (KeyCode::KeyR, "R"),
    (KeyCode::KeyS, "S"),
    (KeyCode::KeyT, "T"),
    (KeyCode::KeyU, "U"),
    (KeyCode::KeyV, "V"),
    (KeyCode::KeyW, "W"),
    (KeyCode::KeyX, "X"),
    (KeyCode::KeyY, "Y"),
    (KeyCode::KeyZ, "Z"),
    (KeyCode::Digit0, "0"),
    (KeyCode::Digit1, "1"),
    (KeyCode::Digit2, "2"),
    (KeyCode::Digit3, "3"),
    (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"),
    (KeyCode::Digit6, "6"),
    (KeyCode::Digit7, "7"),
    (KeyCode::Digit8, "8"),
    (KeyCode::Digit9, "9"),
    (KeyCode::Space, "Space"),
    (KeyCode::ShiftLeft, "L-Shift"),
    (KeyCode::ShiftRight, "R-Shift"),
    (KeyCode::ControlLeft, "L-Ctrl"),
    (KeyCode::ControlRight, "R-Ctrl"),
    (KeyCode::AltLeft, "L-Alt"),
    (KeyCode::AltRight, "R-Alt"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::Enter, "Enter"),
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::Escape, "Esc"),
    (KeyCode::ArrowUp, "Up"),
    (KeyCode::ArrowDown, "Down"),
    (KeyCode::ArrowLeft, "Left"),
    (KeyCode::ArrowRight, "Right"),
    (KeyCode::BracketLeft, "["),
    (KeyCode::BracketRight, "]"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Quote, "'"),
    (KeyCode::Comma, ","),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::Minus, "-"),
    (KeyCode::Equal, "="),
    (KeyCode::Backquote, "`"),
    (KeyCode::F1, "F1"),
    (KeyCode::F2, "F2"),
    (KeyCode::F3, "F3"),
    (KeyCode::F4, "F4"),
    (KeyCode::F5, "F5"),
    (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"),
    (KeyCode::F8, "F8"),
    (KeyCode::F9, "F9"),
    (KeyCode::F10, "F10"),
    (KeyCode::F11, "F11"),
    (KeyCode::F12, "F12"),
];

pub fn key_to_name(key: KeyCode) -> &'static str {
    for &(k, name) in BINDABLE_KEYS {
        if k == key {
            return name;
        }
    }
    "Key"
}

pub fn name_to_key(name: &str) -> Option<KeyCode> {
    for &(k, n) in BINDABLE_KEYS {
        if n.eq_ignore_ascii_case(name) {
            return Some(k);
        }
    }
    None
}
