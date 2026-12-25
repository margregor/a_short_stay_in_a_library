use crate::audio::AudioBank;
use crate::babel::{BabelLibraryEngine, SubmissionResult};
use crate::constants::{
    split_page_lines, BookAddress, CHARS_PER_LINE, CHASM_HALF_WIDTH, LINES_PER_PAGE, PAGES_PER_BOOK,
};
use crate::prng::generate_random_seed;
use crate::save::{
    delete_save_file, format_clock, is_library_dark, load_from_disk, save_to_disk_async, FixedStr,
    SatchelBook, SaveData, MAX_SATCHEL_SIZE,
};
use crate::story::{export_life_story_text, generate_life_story, verify_life_story};
use crate::word_scanner::scan_accidental_words;
use crate::world::{
    sync_player_to_save, ChunkManager, CursorReleaseState, DailyExaminedBooks, FadeAction,
    FadePhase, GameMode, GameSession, HoverTarget, PendingFadeAction, PlayerState,
};
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use std::fs;

#[derive(Resource)]
pub struct TitleInputState {
    pub custom_name: String,
    pub seed: String,
    pub has_existing_save: bool,
    pub existing_summary: String,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct BookReaderState {
    pub archive_mode: bool,
    pub address: Option<BookAddress>,
    pub spine_bytes: [u8; 16],
    pub current_page: usize,
    pub show_ruler: bool,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct ReturnSlotState {
    pub last_result: Option<(BookAddress, SubmissionResult)>,
    pub dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JournalTab {
    #[default]
    Memories,
    Satchel,
}

#[derive(Resource, Default)]
pub struct JournalUiState {
    pub tab: JournalTab,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct PauseUiState {
    pub show_coords: bool,
    pub dirty: bool,
}

#[derive(Component)]
pub struct HudRoot;
#[derive(Component)]
pub struct HudCornerText;
#[derive(Component)]
pub struct HudFpsText;
#[derive(Component)]
pub struct HudCrosshair;
#[derive(Component)]
pub struct HudPromptText;
#[derive(Component)]
pub struct HudSubHintText;
#[derive(Component)]
pub struct HudFallTopText;
#[derive(Component)]
pub struct HudFallBottomText;
#[derive(Component)]
pub struct HudToastText;
#[derive(Component)]
pub struct HudFadeOverlay;

#[derive(Component)]
pub struct ModalRoot;

#[derive(Component, Clone)]
pub enum UiAction {
    StartNew,
    ResumeSave,
    RerollSeed,
    BookPageDelta(i32),
    BookPageSet(usize),
    BookToggleRuler,
    BookToggleSatchel,
    BookExportTxt,
    CloseToPlay,
    SubmitSatchel(usize),
    ReadSatchel(usize),
    JournalTab(JournalTab),
    DropSatchel(usize),
    ToggleMute,
    SensitivityDelta(f32),
    OpenArchive,
    ToggleRevealCoords,
    TeleportNearTarget,
    SaveNow,
    ResetToTitle,
    AscensionContinue,
    AscensionNewLife,
}

const COL_PANEL_BG: Color = Color::srgba(0.09, 0.065, 0.048, 0.96);
const COL_CARD_BG: Color = Color::srgba(0.14, 0.10, 0.072, 0.94);
const COL_BORDER: Color = Color::srgba(0.77, 0.60, 0.30, 0.55);
const COL_BRASS: Color = Color::srgb(0.89, 0.75, 0.48);
const COL_INK_LIGHT: Color = Color::srgb(0.93, 0.88, 0.80);
const COL_INK_MUTED: Color = Color::srgb(0.70, 0.62, 0.51);
const COL_PAPER_BG: Color = Color::srgb(0.945, 0.902, 0.812);
const COL_PAPER_INK: Color = Color::srgb(0.12, 0.09, 0.06);
const COL_BTN: Color = Color::srgba(0.18, 0.13, 0.09, 0.96);
const COL_BTN_HOVER: Color = Color::srgba(0.32, 0.22, 0.13, 0.98);
const COL_BTN_PRIMARY: Color = Color::srgba(0.38, 0.25, 0.12, 0.98);
const COL_BTN_DANGER: Color = Color::srgba(0.38, 0.14, 0.11, 0.96);

pub fn setup_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(10),
            HudRoot,
        ))
        .with_children(|root| {
            // Top-left minimal Wing & 24h Clock ONLY (NO floor/gallery numbers!)
            root.spawn((
                Text::new(""),
                TextFont {
                    font_size: 13.0,
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.97, 0.92, 0.86)),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(20.0),
                    top: Val::Px(16.0),
                    ..default()
                },
                HudCornerText,
            ));

            root.spawn((
                Text::new(""),
                TextFont {
                    font_size: 12.0,
                    ..default()
                },
                TextColor(Color::srgba(1.0, 0.97, 0.92, 0.78)),
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(20.0),
                    top: Val::Px(16.0),
                    ..default()
                },
                HudFpsText,
            ));

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    width: Val::Px(5.0),
                    height: Val::Px(5.0),
                    margin: UiRect {
                        left: Val::Px(-2.5),
                        top: Val::Px(-2.5),
                        ..default()
                    },
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 0.98, 0.93, 0.78)),
                BorderRadius::all(Val::Px(3.0)),
                HudCrosshair,
            ));

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    bottom: Val::Px(46.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Visible,
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.96, 0.88)),
                    HudPromptText,
                ));
            });

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    bottom: Val::Px(22.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Visible,
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgba(1.0, 0.90, 0.74, 0.80)),
                    HudSubHintText,
                ));
            });

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    top: Val::Px(32.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Visible,
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.95, 0.85)),
                    TextLayout::new_with_justify(JustifyText::Center),
                    HudFallTopText,
                ));
            });

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    bottom: Val::Px(36.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Visible,
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.94, 0.82)),
                    HudFallBottomText,
                ));
            });

            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    top: Val::Px(74.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Visible,
            ))
            .with_children(|p| {
                p.spawn((
                    Text::new(""),
                    TextFont {
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(COL_BRASS),
                    HudToastText,
                ));
            });
        });

    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.0)),
        GlobalZIndex(90),
        HudFadeOverlay,
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_hud_system(
    mode: Res<State<GameMode>>,
    player: Res<PlayerState>,
    session: Res<GameSession>,
    diagnostics: Res<DiagnosticsStore>,
    mut hud_vis: Query<&mut Visibility, With<HudRoot>>,
    mut corner_q: Query<&mut Text, (With<HudCornerText>, Without<HudFpsText>, Without<HudPromptText>, Without<HudSubHintText>, Without<HudFallTopText>, Without<HudFallBottomText>, Without<HudToastText>)>,
    mut fps_q: Query<&mut Text, (With<HudFpsText>, Without<HudCornerText>, Without<HudPromptText>, Without<HudSubHintText>, Without<HudFallTopText>, Without<HudFallBottomText>, Without<HudToastText>)>,
    mut prompt_q: Query<&mut Text, (With<HudPromptText>, Without<HudCornerText>, Without<HudFpsText>, Without<HudSubHintText>, Without<HudFallTopText>, Without<HudFallBottomText>, Without<HudToastText>)>,
    mut sub_q: Query<&mut Text, (With<HudSubHintText>, Without<HudCornerText>, Without<HudFpsText>, Without<HudPromptText>, Without<HudFallTopText>, Without<HudFallBottomText>, Without<HudToastText>)>,
    mut fall_top_q: Query<&mut Text, (With<HudFallTopText>, Without<HudCornerText>, Without<HudFpsText>, Without<HudPromptText>, Without<HudSubHintText>, Without<HudFallBottomText>, Without<HudToastText>)>,
    mut fall_bot_q: Query<&mut Text, (With<HudFallBottomText>, Without<HudCornerText>, Without<HudFpsText>, Without<HudPromptText>, Without<HudSubHintText>, Without<HudFallTopText>, Without<HudToastText>)>,
    mut toast_q: Query<&mut Text, (With<HudToastText>, Without<HudCornerText>, Without<HudFpsText>, Without<HudPromptText>, Without<HudSubHintText>, Without<HudFallTopText>, Without<HudFallBottomText>)>,
    mut cross_q: Query<(&mut BackgroundColor, &mut Visibility), (With<HudCrosshair>, Without<HudRoot>)>,
    mut fade_q: Query<&mut BackgroundColor, (With<HudFadeOverlay>, Without<HudCrosshair>)>,
) {
    if let Ok(mut fps_text) = fps_q.get_single_mut() {
        let fps = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|d| d.smoothed());
        let ms = diagnostics
            .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
            .and_then(|d| d.smoothed());
        match (fps, ms) {
            (Some(f), Some(m)) => fps_text.0 = format!("{:.0} FPS · {:.1} ms", f, m),
            (Some(f), None) => fps_text.0 = format!("{:.0} FPS", f),
            _ => {}
        }
    }

    if let Ok(mut bg) = fade_q.get_single_mut() {
        bg.0 = if session.fade_is_death {
            Color::srgba(0.18, 0.02, 0.02, session.fade_alpha)
        } else {
            Color::srgba(0.02, 0.015, 0.01, session.fade_alpha)
        };
    }

    let playing = *mode.get() == GameMode::Playing;
    if let Ok(mut vis) = hud_vis.get_single_mut() {
        *vis = if playing {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if !playing {
        return;
    }

    if let Ok(mut toast) = toast_q.get_single_mut() {
        toast.0 = session
            .toast_message
            .as_ref()
            .map(|(m, _)| m.clone())
            .unwrap_or_default();
    }

    if player.is_falling {
        if let Ok(mut t) = corner_q.get_single_mut() {
            t.0.clear();
        }
        if let Ok(mut t) = prompt_q.get_single_mut() {
            t.0.clear();
        }
        if let Ok(mut t) = sub_q.get_single_mut() {
            t.0.clear();
        }
        if let Ok((_, mut vis)) = cross_q.get_single_mut() {
            *vis = Visibility::Hidden;
        }
        let dist_w = (player.local_x + CHASM_HALF_WIDTH).max(0.0).round() as i32;
        let dist_e = (CHASM_HALF_WIDTH - player.local_x).max(0.0).round() as i32;
        if let Ok(mut t) = fall_top_q.get_single_mut() {
            t.0 = format!("West {}m · East {}m", dist_w, dist_e);
        }
        if let Ok(mut t) = fall_bot_q.get_single_mut() {
            t.0 = match player.grabbable_edge() {
                Some(w) if player.is_fall_fatal() => {
                    format!("[Space / E] Impact {} balcony (fatal)", w.name())
                }
                Some(w) => format!("[Space / E] Grab {} railing", w.name()),
                None => "WASD steer · Shift dive".to_string(),
            };
        }
        return;
    }

    if let Ok(mut t) = fall_top_q.get_single_mut() {
        t.0.clear();
    }
    if let Ok(mut t) = fall_bot_q.get_single_mut() {
        t.0.clear();
    }

    // Minimalist corner clock & wing — zero floor/gallery counters!
    if let Ok(mut t) = corner_q.get_single_mut() {
        t.0 = format!(
            "{} Wing · {}",
            player.wing.name(),
            format_clock(session.save.time_of_day_seconds)
        );
    }

    if let Ok((mut bg, mut vis)) = cross_q.get_single_mut() {
        *vis = Visibility::Visible;
        bg.0 = if player.hover.is_some() {
            Color::srgb(1.0, 0.82, 0.45)
        } else {
            Color::srgba(1.0, 0.98, 0.93, 0.72)
        };
    }

    if let Ok(mut t) = prompt_q.get_single_mut() {
        t.0 = match &player.hover {
            Some(HoverTarget::Book {
                address,
                is_checked,
                ..
            }) => {
                if *is_checked {
                    format!("[E] Volume {} · checked", address.volume + 1)
                } else {
                    format!("[E] Volume {}", address.volume + 1)
                }
            }
            Some(HoverTarget::Bed) => {
                if is_library_dark(session.save.time_of_day_seconds) {
                    "[E] Sleep until lights return".to_string()
                } else {
                    "[E] Sleep".to_string()
                }
            }
            Some(HoverTarget::ReturnSlot) => {
                let count = session.save.satchel_count();
                if count == 0 {
                    "[E] Return Slot".to_string()
                } else {
                    format!("[E] Return Slot ({count})")
                }
            }
            None => String::new(),
        };
    }

    if let Ok(mut t) = sub_q.get_single_mut() {
        t.0 = if player.can_vault_railing {
            "[F / Space] Leap into chasm".to_string()
        } else {
            String::new()
        };
    }
}

#[allow(clippy::too_many_arguments)]
pub fn gameplay_input_system(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    player: Res<PlayerState>,
    mut session: ResMut<GameSession>,
    mut daily_examined: ResMut<DailyExaminedBooks>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut fade_action: ResMut<PendingFadeAction>,
    cursor_state: Res<CursorReleaseState>,
    mut reader_state: ResMut<BookReaderState>,
    mut slot_state: ResMut<ReturnSlotState>,
    mut journal_state: ResMut<JournalUiState>,
    mut pause_state: ResMut<PauseUiState>,
    audio: Res<AudioBank>,
) {
    match *mode.get() {
        GameMode::Playing => {
            if player.is_falling
                || session.fade_phase != FadePhase::None
                || cursor_state.released_by_os
                || cursor_state.just_relocked
            {
                return;
            }
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyP) {
                pause_state.show_coords = false;
                pause_state.dirty = true;
                next_mode.set(GameMode::Pause);
                return;
            }
            if keys.just_pressed(KeyCode::KeyJ) || keys.just_pressed(KeyCode::KeyB) {
                journal_state.dirty = true;
                next_mode.set(GameMode::Journal);
                return;
            }
            if keys.just_pressed(KeyCode::KeyE) || mouse.just_pressed(MouseButton::Left) {
                if let Some(target) = player.hover.clone() {
                    match target {
                        HoverTarget::Book {
                            address,
                            spine_text,
                            ..
                        } => {
                            open_library_book(
                                &mut commands,
                                &audio,
                                &mut daily_examined,
                                &mut chunk_mgr,
                                &mut reader_state,
                                &mut next_mode,
                                address,
                                spine_text,
                                0,
                            );
                        }
                        HoverTarget::Bed => {
                            session.fade_is_death = false;
                            session.fade_phase = FadePhase::FadingOut;
                            fade_action.action = Some(FadeAction::BedSleep);
                        }
                        HoverTarget::ReturnSlot => {
                            slot_state.last_result = None;
                            slot_state.dirty = true;
                            next_mode.set(GameMode::ReturnSlot);
                        }
                    }
                }
            }
        }
        GameMode::BookReader => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyE) {
                sync_player_to_save(&player, &mut session.save);
                save_to_disk_async(session.save.clone());
                next_mode.set(GameMode::Playing);
                return;
            }
            let delta = if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD)
            {
                1
            } else if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
                -1
            } else if keys.just_pressed(KeyCode::PageDown) {
                10
            } else if keys.just_pressed(KeyCode::PageUp) {
                -10
            } else {
                0
            };
            if delta != 0 {
                let next_p = (reader_state.current_page as i32 + delta)
                    .clamp(0, (PAGES_PER_BOOK - 1) as i32) as usize;
                if next_p != reader_state.current_page {
                    reader_state.current_page = next_p;
                    reader_state.dirty = true;
                    audio.play(&mut commands, &audio.page_turn);
                    if !reader_state.archive_mode {
                        session.save.advance_time_of_day(12.0);
                    }
                }
            } else if keys.just_pressed(KeyCode::Home) && reader_state.current_page != 0 {
                reader_state.current_page = 0;
                reader_state.dirty = true;
                audio.play(&mut commands, &audio.page_turn);
            } else if keys.just_pressed(KeyCode::End)
                && reader_state.current_page != PAGES_PER_BOOK - 1
            {
                reader_state.current_page = PAGES_PER_BOOK - 1;
                reader_state.dirty = true;
                audio.play(&mut commands, &audio.page_turn);
            } else if keys.just_pressed(KeyCode::KeyR) {
                reader_state.show_ruler = !reader_state.show_ruler;
                reader_state.dirty = true;
            }
        }
        GameMode::ReturnSlot => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyE) {
                next_mode.set(GameMode::Playing);
            }
        }
        GameMode::Journal => {
            if keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyJ) {
                next_mode.set(GameMode::Playing);
            }
        }
        GameMode::Pause => {
            if keys.just_pressed(KeyCode::Escape) {
                next_mode.set(GameMode::Playing);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn open_library_book(
    commands: &mut Commands,
    audio: &AudioBank,
    daily_examined: &mut DailyExaminedBooks,
    chunk_mgr: &mut ChunkManager,
    reader_state: &mut BookReaderState,
    next_mode: &mut NextState<GameMode>,
    addr: BookAddress,
    spine_bytes: [u8; 16],
    page: usize,
) {
    audio.play(commands, &audio.book_pull);
    if daily_examined.mark_addr(&addr) {
        chunk_mgr.mark_book_chunk_dirty(&addr.floor, &addr.gallery);
    }
    reader_state.archive_mode = false;
    reader_state.address = Some(addr);
    reader_state.spine_bytes = spine_bytes;
    reader_state.current_page = page.min(PAGES_PER_BOOK - 1);
    reader_state.dirty = true;
    next_mode.set(GameMode::BookReader);
}

pub fn title_typing_system(
    mode: Res<State<GameMode>>,
    mut key_events: EventReader<KeyboardInput>,
    mut title_state: ResMut<TitleInputState>,
) {
    if *mode.get() != GameMode::Title {
        key_events.clear();
        return;
    }
    for ev in key_events.read() {
        if !ev.state.is_pressed() {
            continue;
        }
        match &ev.logical_key {
            bevy::input::keyboard::Key::Backspace => {
                if title_state.custom_name.pop().is_some() {
                    title_state.dirty = true;
                }
            }
            bevy::input::keyboard::Key::Space => {
                if title_state.custom_name.len() < 32 {
                    title_state.custom_name.push(' ');
                    title_state.dirty = true;
                }
            }
            bevy::input::keyboard::Key::Character(s) => {
                for ch in s.chars() {
                    if ch.is_ascii_alphabetic() && title_state.custom_name.len() < 32 {
                        title_state.custom_name.push(ch);
                        title_state.dirty = true;
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn despawn_modals(mut commands: Commands, q: Query<Entity, With<ModalRoot>>) {
    for e in q.iter() {
        commands.entity(e).despawn_recursive();
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_active_modal_system(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    session: Res<GameSession>,
    player: Res<PlayerState>,
    audio: Res<AudioBank>,
    mut title_state: ResMut<TitleInputState>,
    mut reader_state: ResMut<BookReaderState>,
    mut slot_state: ResMut<ReturnSlotState>,
    mut journal_state: ResMut<JournalUiState>,
    mut pause_state: ResMut<PauseUiState>,
    existing_modals: Query<Entity, With<ModalRoot>>,
) {
    let cur = *mode.get();
    let needs_rebuild = match cur {
        GameMode::Title => title_state.dirty || existing_modals.is_empty(),
        GameMode::BookReader => reader_state.dirty || existing_modals.is_empty(),
        GameMode::ReturnSlot => slot_state.dirty || existing_modals.is_empty(),
        GameMode::Journal => journal_state.dirty || existing_modals.is_empty(),
        GameMode::Pause => pause_state.dirty || existing_modals.is_empty(),
        GameMode::Ascension => existing_modals.is_empty(),
        GameMode::Playing => {
            if !existing_modals.is_empty() {
                for e in existing_modals.iter() {
                    commands.entity(e).despawn_recursive();
                }
            }
            return;
        }
    };

    if !needs_rebuild {
        return;
    }

    for e in existing_modals.iter() {
        commands.entity(e).despawn_recursive();
    }

    match cur {
        GameMode::Title => {
            title_state.dirty = false;
            spawn_title_modal(&mut commands, &title_state);
        }
        GameMode::BookReader => {
            reader_state.dirty = false;
            spawn_book_reader_modal(&mut commands, &session, &reader_state);
        }
        GameMode::ReturnSlot => {
            slot_state.dirty = false;
            spawn_return_slot_modal(&mut commands, &session, &slot_state);
        }
        GameMode::Journal => {
            journal_state.dirty = false;
            spawn_journal_modal(&mut commands, &session, &journal_state);
        }
        GameMode::Pause => {
            pause_state.dirty = false;
            spawn_pause_modal(&mut commands, &session, &player, &audio, &pause_state);
        }
        GameMode::Ascension => {
            spawn_ascension_modal(&mut commands, &session);
        }
        GameMode::Playing => {}
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn modal_button_system(
    mut commands: Commands,
    mut q: Query<(&Interaction, &UiAction, &mut BackgroundColor), (Changed<Interaction>, With<Button>)>,
    mut next_mode: ResMut<NextState<GameMode>>,
    mut session: ResMut<GameSession>,
    mut daily_examined: ResMut<DailyExaminedBooks>,
    mut player: ResMut<PlayerState>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut title_state: ResMut<TitleInputState>,
    mut reader_state: ResMut<BookReaderState>,
    mut slot_state: ResMut<ReturnSlotState>,
    mut journal_state: ResMut<JournalUiState>,
    mut pause_state: ResMut<PauseUiState>,
    mut audio: ResMut<AudioBank>,
) {
    for (interaction, action, mut bg) in q.iter_mut() {
        match *interaction {
            Interaction::Hovered => bg.0 = COL_BTN_HOVER,
            Interaction::None => bg.0 = button_base_color(action),
            Interaction::Pressed => match action.clone() {
                UiAction::RerollSeed => {
                    title_state.seed = generate_random_seed();
                    title_state.dirty = true;
                }
                UiAction::StartNew => {
                    let seed = title_state.seed.clone();
                    let story = generate_life_story(&seed, &title_state.custom_name);
                    let engine = BabelLibraryEngine::new(seed.clone(), story, None);
                    let save = SaveData::new(
                        &seed,
                        &engine.life_story.profile.full_name,
                        engine.target_address.clone(),
                    );
                    save_to_disk_async(save.clone());
                    session.engine = engine;
                    session.save = save.clone();
                    player.load_from_save(&save);
                    daily_examined.reset_daily_at(&player.floor, &player.gallery);
                    chunk_mgr.clear_all(&mut commands);
                    next_mode.set(GameMode::Playing);
                }
                UiAction::ResumeSave => {
                    if let Some(saved) = load_from_disk() {
                        let seed = saved.world_seed.as_str().to_string();
                        let story = generate_life_story(&seed, saved.custom_name.as_str());
                        let engine = BabelLibraryEngine::new(
                            seed,
                            story,
                            Some(saved.target_address.clone()),
                        );
                        session.engine = engine;
                        session.save = saved.clone();
                        player.load_from_save(&saved);
                        daily_examined.reset_daily_at(&player.floor, &player.gallery);
                        chunk_mgr.clear_all(&mut commands);
                        next_mode.set(GameMode::Playing);
                    }
                }
                UiAction::BookPageDelta(d) => {
                    let next_p = (reader_state.current_page as i32 + d)
                        .clamp(0, (PAGES_PER_BOOK - 1) as i32) as usize;
                    if next_p != reader_state.current_page {
                        reader_state.current_page = next_p;
                        reader_state.dirty = true;
                        audio.play(&mut commands, &audio.page_turn);
                        if !reader_state.archive_mode {
                            session.save.advance_time_of_day(12.0);
                        }
                    }
                }
                UiAction::BookPageSet(p) => {
                    let clamped = p.min(PAGES_PER_BOOK - 1);
                    if clamped != reader_state.current_page {
                        reader_state.current_page = clamped;
                        reader_state.dirty = true;
                        audio.play(&mut commands, &audio.page_turn);
                        if !reader_state.archive_mode {
                            session.save.advance_time_of_day(12.0);
                        }
                    }
                }
                UiAction::BookToggleRuler => {
                    reader_state.show_ruler = !reader_state.show_ruler;
                    reader_state.dirty = true;
                }
                UiAction::BookToggleSatchel => {
                    if let Some(addr) = reader_state.address.clone() {
                        if session.save.remove_from_satchel_by_addr(&addr) {
                            session.toast_message = Some(("Returned volume to shelf.".into(), 2.6));
                        } else {
                            let spine = std::str::from_utf8(&reader_state.spine_bytes).unwrap_or("");
                            let added = session.save.add_to_satchel(SatchelBook {
                                address: addr,
                                spine_text: FixedStr::from_str_trunc(spine),
                            });
                            if added {
                                session.toast_message = Some(("Took volume.".into(), 2.6));
                            } else {
                                session.toast_message = Some((
                                    format!("Satchel full ({MAX_SATCHEL_SIZE}/{MAX_SATCHEL_SIZE})."),
                                    2.6,
                                ));
                            }
                        }
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                        reader_state.dirty = true;
                    }
                }
                UiAction::BookExportTxt => {
                    let p = &session.engine.life_story.profile;
                    let filename = format!(
                        "life_story_{}_{}_410x40x80.txt",
                        p.first_name.replace(' ', "_"),
                        p.last_name.replace(' ', "_")
                    );
                    let raw = export_life_story_text(&session.engine.life_story, false);
                    if fs::write(&filename, raw).is_ok() {
                        session.toast_message = Some((format!("Exported {filename}"), 4.0));
                    }
                }
                UiAction::CloseToPlay => {
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                    next_mode.set(GameMode::Playing);
                }
                UiAction::SubmitSatchel(idx) => {
                    if let Some(item) = session.save.satchel.get(idx).and_then(|s| s.clone()) {
                        let res = session.engine.evaluate_submission(&item.address);
                        if res.is_match {
                            session.save.has_won = true;
                            sync_player_to_save(&player, &mut session.save);
                            save_to_disk_async(session.save.clone());
                            audio.play(&mut commands, &audio.ascension);
                            next_mode.set(GameMode::Ascension);
                        } else {
                            audio.play(&mut commands, &audio.reject);
                            slot_state.last_result = Some((item.address, res));
                            slot_state.dirty = true;
                        }
                    }
                }
                UiAction::ReadSatchel(idx) => {
                    if let Some(item) = session.save.satchel.get(idx).and_then(|s| s.clone()) {
                        let spine = session.engine.get_book_appearance(&item.address).spine_bytes;
                        open_library_book(
                            &mut commands,
                            &audio,
                            &mut daily_examined,
                            &mut chunk_mgr,
                            &mut reader_state,
                            &mut next_mode,
                            item.address,
                            spine,
                            0,
                        );
                    }
                }
                UiAction::JournalTab(tab) => {
                    journal_state.tab = tab;
                    journal_state.dirty = true;
                }
                UiAction::DropSatchel(idx) => {
                    session.save.remove_satchel_slot(idx);
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                    journal_state.dirty = true;
                }
                UiAction::ToggleMute => {
                    audio.muted = !audio.muted;
                    pause_state.dirty = true;
                }
                UiAction::SensitivityDelta(d) => {
                    player.sensitivity = (player.sensitivity + d).clamp(0.0008, 0.0050);
                    pause_state.dirty = true;
                }
                UiAction::OpenArchive => {
                    reader_state.archive_mode = true;
                    reader_state.address = None;
                    reader_state.current_page = 0;
                    reader_state.dirty = true;
                    next_mode.set(GameMode::BookReader);
                }
                UiAction::ToggleRevealCoords => {
                    pause_state.show_coords = !pause_state.show_coords;
                    pause_state.dirty = true;
                }
                UiAction::TeleportNearTarget => {
                    let t = session.engine.target_address.clone();
                    let arrival_gal = t.gallery.with_offset(-1);
                    player.floor = t.floor.clone();
                    player.gallery = arrival_gal;
                    player.wing = t.wing;
                    player.local_x = t.wing.sign() * (CHASM_HALF_WIDTH + 2.2);
                    player.local_y = 0.0;
                    player.local_z = 0.0;
                    player.yaw = std::f32::consts::PI;
                    player.pitch = 0.0;
                    player.is_falling = false;
                    player.day_rel_floor = 0;
                    player.day_rel_gallery = 0;
                    daily_examined.reset_daily_at(&player.floor, &player.gallery);
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                    chunk_mgr.clear_all(&mut commands);
                    session.toast_message = Some((
                        format!(
                            "One gallery from Case {}, Shelf {}, Volume {}.",
                            t.bookcase + 1,
                            t.shelf + 1,
                            t.volume + 1
                        ),
                        5.0,
                    ));
                    next_mode.set(GameMode::Playing);
                }
                UiAction::SaveNow => {
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                    session.toast_message = Some(("Saved.".into(), 2.2));
                }
                UiAction::ResetToTitle | UiAction::AscensionNewLife => {
                    delete_save_file();
                    daily_examined.reset_daily_at(&player.floor, &player.gallery);
                    title_state.has_existing_save = false;
                    title_state.seed = generate_random_seed();
                    title_state.dirty = true;
                    next_mode.set(GameMode::Title);
                }
                UiAction::AscensionContinue => {
                    next_mode.set(GameMode::Playing);
                }
            },
        }
    }
}

fn button_base_color(action: &UiAction) -> Color {
    match action {
        UiAction::StartNew
        | UiAction::ResumeSave
        | UiAction::CloseToPlay
        | UiAction::BookToggleSatchel
        | UiAction::SubmitSatchel(_)
        | UiAction::TeleportNearTarget
        | UiAction::AscensionNewLife => COL_BTN_PRIMARY,
        UiAction::ResetToTitle | UiAction::ToggleRevealCoords | UiAction::DropSatchel(_) => {
            COL_BTN_DANGER
        }
        _ => COL_BTN,
    }
}

fn spawn_btn(parent: &mut ChildBuilder, label: &str, action: UiAction, font_size: f32) {
    let base = button_base_color(&action);
    parent
        .spawn((
            Button,
            action,
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                border: UiRect::all(Val::Px(1.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(base),
            BorderColor(COL_BORDER),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font_size,
                    ..default()
                },
                TextColor(COL_INK_LIGHT),
            ));
        });
}

fn spawn_title_modal(commands: &mut Commands, state: &TitleInputState) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.55)),
            GlobalZIndex(40),
            ModalRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(580.0),
                    max_width: Val::Percent(92.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(14.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(COL_PANEL_BG),
                BorderColor(COL_BORDER),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("BASED ON \"A SHORT STAY IN HELL\""),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(COL_BRASS),
                ));
                card.spawn((
                    Text::new("A Short Stay in a Library"),
                    TextFont {
                        font_size: 32.0,
                        ..default()
                    },
                    TextColor(COL_INK_LIGHT),
                ));
                card.spawn((
                    Text::new(
                        "Somewhere upon these shelves stands a single volume of 410 pages, \
                         40 lines to the page, 80 characters to the line — the exact, word-for-word \
                         story of your life. Find it, drop it into any Return Slot, and your stay ends.",
                    ),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(COL_INK_MUTED),
                ));

                let name_display = if state.custom_name.is_empty() {
                    "(type a name, or leave blank for generated)".to_string()
                } else {
                    format!("{}_", state.custom_name)
                };
                card.spawn((
                    Node {
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(COL_CARD_BG),
                    BorderColor(COL_BORDER),
                ))
                .with_children(|box_n| {
                    box_n.spawn((
                        Text::new(format!("Name: {name_display}\nSeed: {}", state.seed)),
                        TextFont {
                            font_size: 13.0,
                            ..default()
                        },
                        TextColor(COL_INK_LIGHT),
                    ));
                });

                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(10.0),
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|row| {
                    if state.has_existing_save {
                        spawn_btn(
                            row,
                            &format!("Resume ({})", state.existing_summary),
                            UiAction::ResumeSave,
                            14.0,
                        );
                    }
                    spawn_btn(row, "Begin Eternity", UiAction::StartNew, 14.0);
                    spawn_btn(row, "Reroll Seed", UiAction::RerollSeed, 13.0);
                });

                card.spawn((
                    Text::new(
                        "Pregenerates a unique 410-page life story (1,312,000 chars, 29-symbol alphabet) \
                         and places it at an exact 6,373,760-bit coordinate inside a static-size Library \
                         large enough to hold all 29^1,312,000 possible books.",
                    ),
                    TextFont {
                        font_size: 11.0,
                        ..default()
                    },
                    TextColor(COL_INK_MUTED),
                ));
            });
        });
}

fn spawn_book_reader_modal(
    commands: &mut Commands,
    session: &GameSession,
    state: &BookReaderState,
) {
    let page_str = if state.archive_mode {
        session.engine.life_story.pages[state.current_page].clone()
    } else if let Some(addr) = &state.address {
        session.engine.get_page(addr, state.current_page)
    } else {
        " ".repeat(3200)
    };

    let lines = split_page_lines(&page_str);
    let mut formatted = String::with_capacity(3600);
    if state.show_ruler {
        formatted.push_str("    ");
        for c in 1..=CHARS_PER_LINE {
            if c % 10 == 0 {
                formatted.push(char::from_digit((c / 10) as u32, 10).unwrap_or('0'));
            } else if c % 5 == 0 {
                formatted.push('+');
            } else {
                formatted.push('.');
            }
        }
        formatted.push('\n');
    }
    for (idx, line) in lines.iter().enumerate() {
        if state.show_ruler {
            formatted.push_str(&format!("{:02}  ", idx + 1));
        }
        formatted.push_str(line);
        if idx + 1 < LINES_PER_PAGE {
            formatted.push('\n');
        }
    }

    let spine_str = std::str::from_utf8(&state.spine_bytes).unwrap_or("");
    let header_title = if state.archive_mode {
        format!(
            "The Book of Life — {} (Archive Verification)",
            session.engine.life_story.profile.full_name
        )
    } else if let Some(addr) = &state.address {
        format!("{}   |   Spine: \"{}\"", addr.format_local(), spine_str)
    } else {
        "Volume".to_string()
    };

    let footer_info = if state.archive_mode {
        let v = verify_life_story(&session.engine.life_story);
        format!(
            "VERIFIED: {} pages × {} lines × {} chars = {} chars · 29-char alphabet: {}",
            v.page_count,
            LINES_PER_PAGE,
            CHARS_PER_LINE,
            v.total_chars,
            if v.valid { "PASS" } else { "FAIL" }
        )
    } else {
        let words = scan_accidental_words(&page_str);
        if words.is_empty() {
            "No accidental English words (3+ letters) on this page.".to_string()
        } else {
            let preview: Vec<String> = words.into_iter().take(12).collect();
            format!("Accidental English words: {}", preview.join(", "))
        }
    };

    let in_satchel = state
        .address
        .as_ref()
        .is_some_and(|a| session.save.is_in_satchel(a));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.84)),
            GlobalZIndex(50),
            ModalRoot,
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        padding: UiRect::all(Val::Px(14.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        max_height: Val::Percent(97.0),
                        max_width: Val::Percent(97.0),
                        ..default()
                    },
                    BackgroundColor(COL_PANEL_BG),
                    BorderColor(COL_BORDER),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(12.0),
                            ..default()
                        })
                        .with_children(|top| {
                            top.spawn((
                                Text::new(header_title),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(COL_BRASS),
                            ));
                            top.spawn(Node {
                                column_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|btns| {
                                spawn_btn(
                                    btns,
                                    if state.show_ruler {
                                        "Hide Ruler [R]"
                                    } else {
                                        "80x40 Ruler [R]"
                                    },
                                    UiAction::BookToggleRuler,
                                    11.0,
                                );
                                if state.archive_mode {
                                    spawn_btn(btns, "Export .txt", UiAction::BookExportTxt, 11.0);
                                }
                                spawn_btn(btns, "Close [E / Esc]", UiAction::CloseToPlay, 11.0);
                            });
                        });

                    panel
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(COL_PAPER_BG),
                            BorderColor(Color::srgb(0.75, 0.66, 0.50)),
                        ))
                        .with_children(|sheet| {
                            sheet.spawn((
                                Text::new(format!(
                                    "PAGE {} OF {}    ({} LINES × {} CHARS)",
                                    state.current_page + 1,
                                    PAGES_PER_BOOK,
                                    LINES_PER_PAGE,
                                    CHARS_PER_LINE
                                )),
                                TextFont {
                                    font_size: 10.5,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.42, 0.33, 0.22)),
                                Node {
                                    margin: UiRect::bottom(Val::Px(4.0)),
                                    ..default()
                                },
                            ));
                            sheet.spawn((
                                Text::new(formatted),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(COL_PAPER_INK),
                            ));
                        });

                    panel.spawn((
                        Text::new(footer_info),
                        TextFont {
                            font_size: 11.0,
                            ..default()
                        },
                        TextColor(COL_INK_MUTED),
                    ));

                    panel
                        .spawn(Node {
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(10.0),
                            ..default()
                        })
                        .with_children(|bot| {
                            bot.spawn(Node {
                                column_gap: Val::Px(5.0),
                                ..default()
                            })
                            .with_children(|nav| {
                                spawn_btn(nav, "|<", UiAction::BookPageSet(0), 11.0);
                                spawn_btn(nav, "-10", UiAction::BookPageDelta(-10), 11.0);
                                spawn_btn(nav, "< Prev", UiAction::BookPageDelta(-1), 11.0);
                                spawn_btn(nav, "Next >", UiAction::BookPageDelta(1), 11.0);
                                spawn_btn(nav, "+10", UiAction::BookPageDelta(10), 11.0);
                                spawn_btn(
                                    nav,
                                    ">|",
                                    UiAction::BookPageSet(PAGES_PER_BOOK - 1),
                                    11.0,
                                );
                            });

                            if !state.archive_mode {
                                spawn_btn(
                                    bot,
                                    if in_satchel {
                                        "Return to Shelf"
                                    } else {
                                        "Take Volume"
                                    },
                                    UiAction::BookToggleSatchel,
                                    11.0,
                                );
                            }
                        });
                });
        });
}

fn spawn_return_slot_modal(
    commands: &mut Commands,
    session: &GameSession,
    state: &ReturnSlotState,
) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.80)),
            GlobalZIndex(50),
            ModalRoot,
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        width: Val::Px(620.0),
                        max_width: Val::Percent(94.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        padding: UiRect::all(Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(COL_PANEL_BG),
                    BorderColor(COL_BORDER),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|h| {
                            h.spawn((
                                Text::new("Return Slot"),
                                TextFont {
                                    font_size: 22.0,
                                    ..default()
                                },
                                TextColor(COL_BRASS),
                            ));
                            spawn_btn(h, "Close [E / Esc]", UiAction::CloseToPlay, 12.0);
                        });

                    if let Some((addr, res)) = &state.last_result {
                        let mm = match &res.first_mismatch {
                            Some(m) => format!(
                                "First mismatch: Pg {}, Ln {}, Col {} ('{}' vs '{}')",
                                m.page, m.line, m.col, m.found_char, m.expected_char
                            ),
                            None => "No mismatches".to_string(),
                        };
                        panel
                            .spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(4.0),
                                    padding: UiRect::all(Val::Px(12.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(COL_CARD_BG),
                                BorderColor(Color::srgb(0.78, 0.36, 0.28)),
                            ))
                            .with_children(|c| {
                                c.spawn((
                                    Text::new(format!(
                                        "REJECTED · {} ({:.4}% matched · {}/{} · longest run {} chars)\n{}\n{}",
                                        addr.format_local(),
                                        res.match_percent,
                                        res.matched_chars,
                                        res.total_chars,
                                        res.longest_run,
                                        mm,
                                        res.verdict
                                    )),
                                    TextFont {
                                        font_size: 12.0,
                                        ..default()
                                    },
                                    TextColor(COL_INK_LIGHT),
                                ));
                            });
                    }

                    if session.save.satchel_count() == 0 {
                        panel.spawn((
                            Text::new(
                                "No books carried. Pull a book from a shelf and take it to drop it into the slot.",
                            ),
                            TextFont {
                                font_size: 13.0,
                                ..default()
                            },
                            TextColor(COL_INK_MUTED),
                        ));
                    } else {
                        for (i, slot) in session.save.satchel.iter().enumerate() {
                            let Some(b) = slot else { continue };
                            panel
                                .spawn((
                                    Node {
                                        flex_direction: FlexDirection::Row,
                                        justify_content: JustifyContent::SpaceBetween,
                                        align_items: AlignItems::Center,
                                        padding: UiRect::all(Val::Px(10.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(COL_CARD_BG),
                                    BorderColor(COL_BORDER),
                                ))
                                .with_children(|row| {
                                    row.spawn((
                                        Text::new(format!(
                                            "\"{}\"\n{}",
                                            b.spine_text.as_str(),
                                            b.address.format_local()
                                        )),
                                        TextFont {
                                            font_size: 12.0,
                                            ..default()
                                        },
                                        TextColor(COL_INK_LIGHT),
                                    ));
                                    row.spawn(Node {
                                        column_gap: Val::Px(6.0),
                                        ..default()
                                    })
                                    .with_children(|btns| {
                                        spawn_btn(btns, "Read", UiAction::ReadSatchel(i), 11.0);
                                        spawn_btn(
                                            btns,
                                            "Drop Into Slot",
                                            UiAction::SubmitSatchel(i),
                                            11.0,
                                        );
                                    });
                                });
                        }
                    }
                });
        });
}

fn spawn_journal_modal(
    commands: &mut Commands,
    session: &GameSession,
    state: &JournalUiState,
) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.80)),
            GlobalZIndex(50),
            ModalRoot,
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        width: Val::Px(780.0),
                        max_width: Val::Percent(94.0),
                        max_height: Val::Percent(90.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        padding: UiRect::all(Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        overflow: Overflow::clip_y(),
                        ..default()
                    },
                    BackgroundColor(COL_PANEL_BG),
                    BorderColor(COL_BORDER),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|h| {
                            h.spawn((
                                Text::new("Memories & Satchel"),
                                TextFont {
                                    font_size: 22.0,
                                    ..default()
                                },
                                TextColor(COL_BRASS),
                            ));
                            spawn_btn(h, "Close [J / Esc]", UiAction::CloseToPlay, 12.0);
                        });

                    panel
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|tabs| {
                            spawn_btn(
                                tabs,
                                "Memories",
                                UiAction::JournalTab(JournalTab::Memories),
                                12.0,
                            );
                            spawn_btn(
                                tabs,
                                &format!(
                                    "Satchel ({}/{})",
                                    session.save.satchel_count(),
                                    MAX_SATCHEL_SIZE
                                ),
                                UiAction::JournalTab(JournalTab::Satchel),
                                12.0,
                            );
                        });

                    match state.tab {
                        JournalTab::Memories => {
                            let p = &session.engine.life_story.profile;
                            panel
                                .spawn((
                                    Node {
                                        padding: UiRect::all(Val::Px(12.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(COL_CARD_BG),
                                    BorderColor(COL_BRASS),
                                ))
                                .with_children(|c| {
                                    c.spawn((
                                        Text::new(format!(
                                            "Who You Were: {} ({}–{}, age {}) · {}\nOccupation: {} · Parents: {} & {} · Partner: {} · Child: {}",
                                            p.full_name,
                                            p.birth_year,
                                            p.death_year,
                                            p.death_age,
                                            p.town,
                                            p.occupation,
                                            p.mother_name,
                                            p.father_name,
                                            p.partner_name,
                                            p.child_name
                                        )),
                                        TextFont {
                                            font_size: 12.0,
                                            ..default()
                                        },
                                        TextColor(COL_INK_LIGHT),
                                    ));
                                });

                            for m in session.engine.life_story.memories.iter().take(6) {
                                panel
                                    .spawn((
                                        Node {
                                            padding: UiRect::all(Val::Px(10.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(COL_CARD_BG),
                                        BorderColor(COL_BORDER),
                                    ))
                                    .with_children(|c| {
                                        c.spawn((
                                            Text::new(format!(
                                                "{} ({} · near Page {})\n\"{}...\"",
                                                m.title, m.era, m.page_number, m.excerpt
                                            )),
                                            TextFont {
                                                font_size: 11.5,
                                                ..default()
                                            },
                                            TextColor(COL_INK_MUTED),
                                        ));
                                    });
                            }
                        }
                        JournalTab::Satchel => {
                            if session.save.satchel_count() == 0 {
                                panel.spawn((
                                    Text::new("No books currently carried."),
                                    TextFont {
                                        font_size: 12.0,
                                        ..default()
                                    },
                                    TextColor(COL_INK_MUTED),
                                ));
                            } else {
                                for (i, slot) in session.save.satchel.iter().enumerate() {
                                    let Some(b) = slot else { continue };
                                    panel
                                        .spawn((
                                            Node {
                                                justify_content: JustifyContent::SpaceBetween,
                                                align_items: AlignItems::Center,
                                                padding: UiRect::all(Val::Px(8.0)),
                                                border: UiRect::all(Val::Px(1.0)),
                                                ..default()
                                            },
                                            BackgroundColor(COL_CARD_BG),
                                            BorderColor(COL_BORDER),
                                        ))
                                        .with_children(|row| {
                                            row.spawn((
                                                Text::new(format!(
                                                    "\"{}\" · {}",
                                                    b.spine_text.as_str(),
                                                    b.address.format_local()
                                                )),
                                                TextFont {
                                                    font_size: 11.5,
                                                    ..default()
                                                },
                                                TextColor(COL_INK_LIGHT),
                                            ));
                                            row.spawn(Node {
                                                column_gap: Val::Px(6.0),
                                                ..default()
                                            })
                                            .with_children(|btns| {
                                                spawn_btn(btns, "Open", UiAction::ReadSatchel(i), 11.0);
                                                spawn_btn(
                                                    btns,
                                                    "Discard",
                                                    UiAction::DropSatchel(i),
                                                    11.0,
                                                );
                                            });
                                        });
                                }
                            }
                        }
                    }
                });
        });
}

fn spawn_pause_modal(
    commands: &mut Commands,
    session: &GameSession,
    player: &PlayerState,
    audio: &AudioBank,
    state: &PauseUiState,
) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.80)),
            GlobalZIndex(50),
            ModalRoot,
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        width: Val::Px(700.0),
                        max_width: Val::Percent(94.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        padding: UiRect::all(Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(COL_PANEL_BG),
                    BorderColor(COL_BORDER),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            align_items: AlignItems::Center,
                            ..default()
                        })
                        .with_children(|h| {
                            h.spawn((
                                Text::new(format!(
                                    "Menu & Archive  ·  Seed: {}",
                                    session.save.world_seed.as_str()
                                )),
                                TextFont {
                                    font_size: 19.0,
                                    ..default()
                                },
                                TextColor(COL_BRASS),
                            ));
                            spawn_btn(h, "Resume [Esc]", UiAction::CloseToPlay, 12.0);
                        });

                    panel
                        .spawn((
                            Node {
                                padding: UiRect::all(Val::Px(12.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(COL_CARD_BG),
                            BorderColor(COL_BORDER),
                        ))
                        .with_children(|c| {
                            c.spawn((
                                Text::new(
                                    "WASD / Arrows: Walk, climb stairs, or steer while falling  ·  Shift: Run / Dive\n\
                                     E / Click: Open book, Sleep in a dormitory bed, Use Return Slot  (E also closes books)\n\
                                     F / Space (at railing): Leap into chasm  ·  Space (near edge while falling): Grab railing\n\
                                     J: Memories & Satchel  ·  Esc: Menu & Archive  ·  Shelves reset every morning",
                                ),
                                TextFont {
                                    font_size: 11.5,
                                    ..default()
                                },
                                TextColor(COL_INK_MUTED),
                            ));
                        });

                    panel
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            align_items: AlignItems::Center,
                            flex_wrap: FlexWrap::Wrap,
                            row_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            spawn_btn(
                                row,
                                if audio.muted {
                                    "Unmute Audio"
                                } else {
                                    "Mute Audio"
                                },
                                UiAction::ToggleMute,
                                12.0,
                            );
                            spawn_btn(row, "Sens -", UiAction::SensitivityDelta(-0.0004), 12.0);
                            row.spawn((
                                Text::new(format!("Look: {:.1}", player.sensitivity * 1000.0)),
                                TextFont {
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(COL_INK_LIGHT),
                            ));
                            spawn_btn(row, "Sens +", UiAction::SensitivityDelta(0.0004), 12.0);
                            spawn_btn(row, "Save Now", UiAction::SaveNow, 12.0);
                        });

                    panel
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(10.0),
                                padding: UiRect::all(Val::Px(14.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.18, 0.09, 0.07, 0.88)),
                            BorderColor(Color::srgba(0.78, 0.36, 0.28, 0.65)),
                        ))
                        .with_children(|sp| {
                            sp.spawn((
                                Text::new("Archive Verification & Coordinate Oracle (Spoilers)"),
                                TextFont {
                                    font_size: 14.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.95, 0.70, 0.64)),
                            ));
                            sp.spawn(Node {
                                column_gap: Val::Px(8.0),
                                flex_wrap: FlexWrap::Wrap,
                                row_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|btns| {
                                spawn_btn(
                                    btns,
                                    "Inspect 410-Page Life Story & Export .txt",
                                    UiAction::OpenArchive,
                                    12.0,
                                );
                                spawn_btn(
                                    btns,
                                    if state.show_coords {
                                        "Hide Coordinates"
                                    } else {
                                        "Reveal True Coordinates"
                                    },
                                    UiAction::ToggleRevealCoords,
                                    12.0,
                                );
                            });

                            if state.show_coords {
                                sp.spawn((
                                    Text::new(session.engine.target_address.format_oracle_preview()),
                                    TextFont {
                                        font_size: 11.5,
                                        ..default()
                                    },
                                    TextColor(COL_BRASS),
                                ));
                                spawn_btn(
                                    sp,
                                    "Teleport 1 Gallery Away (Debug / Witness Ending)",
                                    UiAction::TeleportNearTarget,
                                    12.0,
                                );
                            }
                        });

                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        })
                        .with_children(|foot| {
                            spawn_btn(foot, "Start Over", UiAction::ResetToTitle, 12.0);
                            spawn_btn(foot, "Return to the Halls", UiAction::CloseToPlay, 12.0);
                        });
                });
        });
}

fn spawn_ascension_modal(commands: &mut Commands, session: &GameSession) {
    let p = &session.engine.life_story.profile;
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.98, 0.94, 0.85, 0.94)),
            GlobalZIndex(60),
            ModalRoot,
        ))
        .with_children(|bg| {
            bg.spawn((
                Node {
                    width: Val::Px(640.0),
                    max_width: Val::Percent(92.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(16.0),
                    padding: UiRect::all(Val::Px(32.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.99, 0.97, 0.92)),
                BorderColor(Color::srgb(0.71, 0.52, 0.22)),
            ))
            .with_children(|card| {
                card.spawn((
                    Text::new("THE BRASS DOOR OPENS"),
                    TextFont {
                        font_size: 12.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.55, 0.36, 0.11)),
                ));
                card.spawn((
                    Text::new("Your Stay Has Ended"),
                    TextFont {
                        font_size: 30.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.24, 0.15, 0.05)),
                ));
                card.spawn((
                    Text::new(format!(
                        "All 1,312,000 characters of {} matched without a single misplaced comma or letter. \
                         The overhead lights brighten until the oak shelves dissolve into the morning \
                         light of {} in {}.",
                        p.full_name, p.street, p.town
                    )),
                    TextFont {
                        font_size: 15.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.22, 0.15, 0.08)),
                ));
                card.spawn(Node {
                    column_gap: Val::Px(12.0),
                    ..default()
                })
                .with_children(|row| {
                    spawn_btn(
                        row,
                        "Walk the Halls Once More",
                        UiAction::AscensionContinue,
                        13.0,
                    );
                    spawn_btn(row, "Begin Another Life", UiAction::AscensionNewLife, 13.0);
                });
            });
        });
}
