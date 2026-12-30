use crate::audio::AudioBank;
use crate::babel::BabelLibraryEngine;
use crate::constants::{
    split_page_lines, BookAddress, CHASM_HALF_WIDTH, EYE_HEIGHT, LINES_PER_PAGE, PAGES_PER_BOOK,
};
use crate::prng::generate_random_seed;
use crate::save::{
    delete_save_file, load_from_disk, save_to_disk_async, FixedStr, SatchelBook, SaveData,
    SpawnPreset, MAX_SATCHEL_SIZE,
};
use crate::settings::{key_to_name, ControlAction, KeyBindings, UserSettings, BINDABLE_KEYS};
use crate::story::{export_life_story_text, generate_life_story};
use crate::world::{
    request_web_pointer_lock, sync_player_to_save, ChunkManager, CursorReleaseState,
    DailyExaminedBooks, FadeAction, FadePhase, FallingBookPool, GameMode, GameSession, HoverTarget,
    PendingFadeAction, PlayerState,
};
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::keyboard::KeyboardInput;
#[cfg(target_arch = "wasm32")]
use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;
#[cfg(target_arch = "wasm32")]
use bevy::render::render_asset::RenderAssetUsages;
#[cfg(target_arch = "wasm32")]
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
#[cfg(target_arch = "wasm32")]
use bevy::ui::UiStack;
#[cfg(target_arch = "wasm32")]
use bevy::window::PrimaryWindow;
#[cfg(not(target_arch = "wasm32"))]
use std::fs;

#[derive(Resource)]
pub struct TitleInputState {
    pub custom_name: String,
    pub seed: String,
    pub has_existing_save: bool,
    pub existing_summary: String,
    #[cfg(target_arch = "wasm32")]
    pub idb_synced: bool,
    pub listening_for: Option<ControlAction>,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct BookReaderState {
    pub archive_mode: bool,
    pub address: Option<BookAddress>,
    pub spine_bytes: [u8; 16],
    pub current_page: usize,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct ReturnSlotState {
    /// Book currently falling down the brass chute (evaluated after it drops in).
    pub pending_drop: Option<(BookAddress, String, f32)>,
    pub last_outcome: Option<String>,
    pub dirty: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JournalTab {
    #[default]
    LifeStory,
    Satchel,
}

#[derive(Resource, Default)]
pub struct JournalUiState {
    pub tab: JournalTab,
    pub story_page: usize,
    pub popup: Option<(String, String)>,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct PauseUiState {
    #[cfg(debug_assertions)]
    pub show_coords: bool,
    pub listening_for: Option<ControlAction>,
    pub popup: Option<(String, String)>,
    pub dirty: bool,
}

#[derive(Resource, Default)]
pub struct WebVirtualCursor {
    #[cfg(target_arch = "wasm32")]
    pub active: bool,
    #[cfg(target_arch = "wasm32")]
    pub pos: Vec2,
}

#[cfg(target_arch = "wasm32")]
#[derive(Component)]
pub struct WebVirtualCursorNode;

#[derive(Component)]
pub struct HudRoot;
#[derive(Component)]
pub struct HudFpsText;
#[derive(Component)]
pub struct HudCrosshair;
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
    ExportArchiveTxt,
    CloseToPlay,
    SubmitSatchel(usize),
    ReadSatchel(usize),
    HoldSatchel(usize),
    ReadHand,
    StowHand,
    DropHand,
    JournalTab(JournalTab),
    JournalStoryPageDelta(i32),
    JournalStoryPageSet(usize),
    DropSatchel(usize),
    ToggleMute,
    ToggleShowFps,
    SensitivityDelta(f32),
    StartRebind(ControlAction),
    ResetControls,
    OpenArchive,
    #[cfg(debug_assertions)]
    ToggleRevealCoords,
    #[cfg(debug_assertions)]
    TeleportNearTarget,
    DismissPopup,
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

#[cfg(target_arch = "wasm32")]
fn build_software_cursor_image() -> Image {
    // 16x22 classic arrow pointer with hotspot at top-left (0, 0).
    // '#' = dark espresso outline, '.' = warm ivory fill, ' ' = transparent.
    const PATTERN: [&str; 22] = [
        "#               ",
        "##              ",
        "#.#             ",
        "#..#            ",
        "#...#           ",
        "#....#          ",
        "#.....#         ",
        "#......#        ",
        "#.......#       ",
        "#........#      ",
        "#.........#     ",
        "#..........#    ",
        "#...........#   ",
        "#......######   ",
        "#...#..#        ",
        "#..# #..#       ",
        "#.#  #..#       ",
        "##    #..#      ",
        "#     #..#      ",
        "       #..#     ",
        "       #..#     ",
        "        ##      ",
    ];
    let w = 16u32;
    let h = PATTERN.len() as u32;
    let mut data = vec![0u8; (w * h * 4) as usize];
    for (y, row) in PATTERN.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            let idx = (y * w as usize + x) * 4;
            match ch {
                b'#' => {
                    data[idx] = 22;
                    data[idx + 1] = 16;
                    data[idx + 2] = 11;
                    data[idx + 3] = 255;
                }
                b'.' => {
                    data[idx] = 250;
                    data[idx + 1] = 242;
                    data[idx + 2] = 224;
                    data[idx + 3] = 255;
                }
                _ => {}
            }
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = bevy::image::ImageSampler::nearest();
    img
}

pub fn setup_hud(
    mut commands: Commands,
    #[cfg(target_arch = "wasm32")] mut images: ResMut<Assets<Image>>,
) {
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
            // Optional top-right FPS counter (off by default, toggleable in Pause menu)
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

    #[cfg(target_arch = "wasm32")]
    {
        let cursor_tex = images.add(build_software_cursor_image());
        commands.spawn((
            ImageNode::new(cursor_tex),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(16.0),
                height: Val::Px(22.0),
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(100),
            WebVirtualCursorNode,
        ));
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn update_web_virtual_cursor_system() {}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_web_virtual_cursor_system(
    mode: Res<State<GameMode>>,
    cursor_state: Res<CursorReleaseState>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: EventReader<MouseMotion>,
    mut virtual_cursor: ResMut<WebVirtualCursor>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui_stack: Res<UiStack>,
    mut cursor_node_q: Query<(&mut Node, &mut Visibility), With<WebVirtualCursorNode>>,
    mut buttons_q: Query<
        (
            &ComputedNode,
            &GlobalTransform,
            Option<&CalculatedClip>,
            &ViewVisibility,
            &mut Interaction,
        ),
        With<Button>,
    >,
) {
    let in_modal = !matches!(*mode.get(), GameMode::Playing | GameMode::Title);
    let should_be_active = in_modal && cursor_state.pointer_locked;

    if !should_be_active {
        virtual_cursor.active = false;
        mouse_motion.clear();
        if let Ok((_, mut vis)) = cursor_node_q.get_single_mut() {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
        return;
    }

    let Ok(window) = windows.get_single() else {
        mouse_motion.clear();
        return;
    };

    let w = window.width().max(1.0);
    let h = window.height().max(1.0);
    if !virtual_cursor.active {
        virtual_cursor.active = true;
        virtual_cursor.pos = Vec2::new(w * 0.5, h * 0.5);
        mouse_motion.clear();
    } else {
        for ev in mouse_motion.read() {
            virtual_cursor.pos += ev.delta;
        }
        virtual_cursor.pos.x = virtual_cursor.pos.x.clamp(0.0, w - 1.0);
        virtual_cursor.pos.y = virtual_cursor.pos.y.clamp(0.0, h - 1.0);
    }

    if let Ok((mut node, mut vis)) = cursor_node_q.get_single_mut() {
        node.left = Val::Px(virtual_cursor.pos.x);
        node.top = Val::Px(virtual_cursor.pos.y);
        if *vis != Visibility::Visible {
            *vis = Visibility::Visible;
        }
    }

    let phys_cursor = virtual_cursor.pos * window.scale_factor();
    let clicked = mouse.just_pressed(MouseButton::Left);
    let mut hit_found = false;

    for &entity in ui_stack.uinodes.iter().rev() {
        let Ok((computed, global_tf, clip, view_vis, mut interaction)) =
            buttons_q.get_mut(entity)
        else {
            continue;
        };

        if !view_vis.get() {
            interaction.set_if_neq(Interaction::None);
            continue;
        }

        if !hit_found {
            let node_rect =
                Rect::from_center_size(global_tf.translation().truncate(), computed.size());
            let visible_rect = clip
                .map(|c| node_rect.intersect(c.clip))
                .unwrap_or(node_rect);
            if visible_rect.contains(phys_cursor) {
                hit_found = true;
                let next = if clicked {
                    Interaction::Pressed
                } else {
                    Interaction::Hovered
                };
                interaction.set_if_neq(next);
                continue;
            }
        }

        interaction.set_if_neq(Interaction::None);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_hud_system(
    mode: Res<State<GameMode>>,
    player: Res<PlayerState>,
    session: Res<GameSession>,
    settings: Res<UserSettings>,
    diagnostics: Res<DiagnosticsStore>,
    mut hud_vis: Query<&mut Visibility, With<HudRoot>>,
    mut fps_q: Query<&mut Text, (With<HudFpsText>, Without<HudToastText>)>,
    mut toast_q: Query<&mut Text, (With<HudToastText>, Without<HudFpsText>)>,
    mut cross_q: Query<(&mut BackgroundColor, &mut Visibility), (With<HudCrosshair>, Without<HudRoot>)>,
    mut fade_q: Query<&mut BackgroundColor, (With<HudFadeOverlay>, Without<HudCrosshair>)>,
) {
    if let Ok(mut fps_text) = fps_q.get_single_mut() {
        if settings.show_fps {
            let fps = diagnostics
                .get(&FrameTimeDiagnosticsPlugin::FPS)
                .and_then(|d| d.smoothed());
            let ms = diagnostics
                .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
                .and_then(|d| d.smoothed());
            match (fps, ms) {
                (Some(f), Some(m)) => fps_text.0 = format!("{:.0} FPS | {:.1} ms", f, m),
                (Some(f), None) => fps_text.0 = format!("{:.0} FPS", f),
                _ => {}
            }
        } else if !fps_text.0.is_empty() {
            fps_text.0.clear();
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

    if let Ok((mut bg, mut vis)) = cross_q.get_single_mut() {
        if player.is_falling {
            *vis = Visibility::Hidden;
        } else {
            *vis = Visibility::Visible;
            bg.0 = if player.hover.is_some() {
                Color::srgb(1.0, 0.82, 0.45)
            } else {
                Color::srgba(1.0, 0.98, 0.93, 0.72)
            };
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn tick_return_slot_drop_system(
    mut commands: Commands,
    time: Res<Time>,
    mode: Res<State<GameMode>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    player: Res<PlayerState>,
    mut session: ResMut<GameSession>,
    mut slot_state: ResMut<ReturnSlotState>,
    audio: Res<AudioBank>,
) {
    let Some((_, _, ref mut timer)) = slot_state.pending_drop else {
        return;
    };
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }

    if let Some((addr, spine, _)) = slot_state.pending_drop.take() {
        let res = session.engine.evaluate_submission(&addr);
        if res.is_match {
            session.save.has_won = true;
            sync_player_to_save(&player, &mut session.save);
            save_to_disk_async(session.save.clone());
            audio.play(&mut commands, &audio.ascension);
            next_mode.set(GameMode::Ascension);
        } else {
            audio.play(&mut commands, &audio.reject);
            slot_state.last_outcome = Some(format!(
                "\"{spine}\" fell down the chute and vanished. Nothing happened."
            ));
            slot_state.dirty = true;
            if *mode.get() == GameMode::Playing {
                session.toast_message = Some((
                    "The volume vanished down the chute. Nothing happened.".into(),
                    3.2,
                ));
            }
        }
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct UiModalStates<'w> {
    pub reader: ResMut<'w, BookReaderState>,
    pub slot: ResMut<'w, ReturnSlotState>,
    pub journal: ResMut<'w, JournalUiState>,
    pub pause: ResMut<'w, PauseUiState>,
}

#[allow(clippy::too_many_arguments)]
pub fn gameplay_input_system(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    mut next_mode: ResMut<NextState<GameMode>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut settings: ResMut<UserSettings>,
    player: Res<PlayerState>,
    mut session: ResMut<GameSession>,
    mut daily_examined: ResMut<DailyExaminedBooks>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut fade_action: ResMut<PendingFadeAction>,
    mut falling_books: ResMut<FallingBookPool>,
    cursor_state: Res<CursorReleaseState>,
    mut modals: UiModalStates,
    audio: Res<AudioBank>,
) {
    let reader_state = &mut modals.reader;
    let slot_state = &mut modals.slot;
    let journal_state = &mut modals.journal;
    let pause_state = &mut modals.pause;
    match *mode.get() {
        GameMode::Playing => {
            if session.fade_phase != FadePhase::None {
                return;
            }
            // Menu is always accessible, including while falling or after unlocking the browser cursor!
            if keys.just_pressed(settings.keys.pause) {
                #[cfg(debug_assertions)]
                {
                    pause_state.show_coords = false;
                }
                pause_state.listening_for = None;
                pause_state.popup = None;
                pause_state.dirty = true;
                next_mode.set(GameMode::Pause);
                return;
            }
            if cursor_state.released_by_os || cursor_state.just_relocked {
                return;
            }

            // Right-clicking anywhere while holding a book in hand stows it into the satchel (unless full)
            if mouse.just_pressed(MouseButton::Right) && session.save.in_hand.is_some() {
                match session.save.stow_hand_to_satchel() {
                    Ok(true) => {
                        audio.play(&mut commands, &audio.book_pull);
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                    }
                    Err(()) => {
                        session.toast_message = Some((
                            format!("Satchel full ({MAX_SATCHEL_SIZE}/{MAX_SATCHEL_SIZE})."),
                            2.4,
                        ));
                    }
                    Ok(false) => {}
                }
                return;
            }

            // Left-clicking while falling with a book in hand drops it into the chasm
            if player.is_falling {
                if mouse.just_pressed(MouseButton::Left) && session.save.in_hand.is_some() {
                    toss_held_book_into_chasm(
                        &mut commands,
                        &audio,
                        &player,
                        &mut session,
                        &mut daily_examined,
                        &mut chunk_mgr,
                        &mut falling_books,
                    );
                }
                return;
            }

            if keys.just_pressed(settings.keys.journal) {
                journal_state.popup = None;
                journal_state.dirty = true;
                next_mode.set(GameMode::Journal);
                return;
            }

            if keys.just_pressed(settings.keys.take_book) || mouse.just_pressed(MouseButton::Right)
            {
                if let Some(HoverTarget::Book {
                    address,
                    spine_text,
                    ..
                }) = player.hover.clone()
                {
                    let spine = std::str::from_utf8(&spine_text).unwrap_or("");
                    let taken = session.save.take_into_hand(SatchelBook {
                        address: address.clone(),
                        spine_text: FixedStr::from_str_trunc(spine),
                    });
                    if taken {
                        audio.play(&mut commands, &audio.book_pull);
                        daily_examined.set_missing_addr(&address, true);
                        chunk_mgr.mark_book_chunk_dirty(&address.floor, &address.gallery);
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                    } else {
                        session.toast_message = Some((
                            format!("Satchel full ({MAX_SATCHEL_SIZE}/{MAX_SATCHEL_SIZE})."),
                            2.4,
                        ));
                    }
                    return;
                }
            }

            if keys.just_pressed(settings.keys.interact) || mouse.just_pressed(MouseButton::Left) {
                if let Some(target) = player.hover.clone() {
                    match target {
                        HoverTarget::Book {
                            address,
                            spine_text,
                            ..
                        } => {
                            // Any interaction with another book moves the book in hand to satchel unless full
                            if session.save.in_hand.is_some()
                                && session.save.stow_hand_to_satchel().is_err()
                            {
                                session.toast_message = Some((
                                    format!(
                                        "Satchel full ({MAX_SATCHEL_SIZE}/{MAX_SATCHEL_SIZE})."
                                    ),
                                    2.4,
                                ));
                            }
                            open_library_book(
                                &mut commands,
                                &audio,
                                &mut daily_examined,
                                &mut chunk_mgr,
                                reader_state,
                                &mut next_mode,
                                address,
                                spine_text,
                                0,
                            );
                        }
                        HoverTarget::Bed => {
                            // Any interaction with a bed moves the book in hand to satchel unless full
                            if session.save.in_hand.is_some() {
                                let _ = session.save.stow_hand_to_satchel();
                            }
                            session.fade_is_death = false;
                            session.fade_phase = FadePhase::FadingOut;
                            fade_action.action = Some(FadeAction::BedSleep);
                        }
                        HoverTarget::ReturnSlot => {
                            // Interacting with the Return Slot while holding a book drops it in immediately!
                            if session.save.in_hand.is_some() {
                                if slot_state.pending_drop.is_none() {
                                    if let Some(item) = session.save.in_hand.take() {
                                        daily_examined.set_missing_addr(&item.address, true);
                                        chunk_mgr.mark_book_chunk_dirty(
                                            &item.address.floor,
                                            &item.address.gallery,
                                        );
                                        sync_player_to_save(&player, &mut session.save);
                                        save_to_disk_async(session.save.clone());
                                        audio.play(&mut commands, &audio.book_pull);
                                        slot_state.last_outcome = None;
                                        slot_state.pending_drop = Some((
                                            item.address,
                                            item.spine_text.as_str().to_string(),
                                            0.85,
                                        ));
                                    }
                                }
                            } else {
                                if slot_state.pending_drop.is_none() {
                                    slot_state.last_outcome = None;
                                }
                                slot_state.dirty = true;
                                next_mode.set(GameMode::ReturnSlot);
                            }
                        }
                    }
                } else if mouse.just_pressed(MouseButton::Left)
                    && session.save.in_hand.is_some()
                    && player.is_at_chasm_edge()
                {
                    // Left-clicking while standing at the chasm edge drops the held book into the chasm!
                    toss_held_book_into_chasm(
                        &mut commands,
                        &audio,
                        &player,
                        &mut session,
                        &mut daily_examined,
                        &mut chunk_mgr,
                        &mut falling_books,
                    );
                }
            }
        }
        GameMode::BookReader => {
            #[cfg(not(target_arch = "wasm32"))]
            let esc_close = keys.just_pressed(KeyCode::Escape);
            #[cfg(target_arch = "wasm32")]
            let esc_close = false;
            if keys.just_pressed(settings.keys.pause)
                || esc_close
                || keys.just_pressed(settings.keys.interact)
                || mouse.just_pressed(MouseButton::Right)
            {
                sync_player_to_save(&player, &mut session.save);
                save_to_disk_async(session.save.clone());
                next_mode.set(GameMode::Playing);
                return;
            }
            if !reader_state.archive_mode && keys.just_pressed(settings.keys.take_book) {
                if let Some(addr) = reader_state.address.clone() {
                    if session.save.remove_held_or_satchel_by_addr(&addr) {
                        audio.play(&mut commands, &audio.book_pull);
                        daily_examined.set_missing_addr(&addr, false);
                        chunk_mgr.mark_book_chunk_dirty(&addr.floor, &addr.gallery);
                    } else {
                        let spine = std::str::from_utf8(&reader_state.spine_bytes).unwrap_or("");
                        let taken = session.save.take_into_hand(SatchelBook {
                            address: addr.clone(),
                            spine_text: FixedStr::from_str_trunc(spine),
                        });
                        if taken {
                            audio.play(&mut commands, &audio.book_pull);
                            daily_examined.set_missing_addr(&addr, true);
                            chunk_mgr.mark_book_chunk_dirty(&addr.floor, &addr.gallery);
                        } else {
                            session.toast_message = Some((
                                format!("Satchel full ({MAX_SATCHEL_SIZE}/{MAX_SATCHEL_SIZE})."),
                                2.4,
                            ));
                        }
                    }
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                }
                next_mode.set(GameMode::Playing);
                return;
            }
            let delta = if keys.just_pressed(KeyCode::ArrowRight)
                || keys.just_pressed(settings.keys.move_right)
            {
                1
            } else if keys.just_pressed(KeyCode::ArrowLeft)
                || keys.just_pressed(settings.keys.move_left)
            {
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
            }
        }
        GameMode::ReturnSlot => {
            #[cfg(not(target_arch = "wasm32"))]
            let esc_close = keys.just_pressed(KeyCode::Escape);
            #[cfg(target_arch = "wasm32")]
            let esc_close = false;
            if keys.just_pressed(settings.keys.pause)
                || esc_close
                || keys.just_pressed(settings.keys.interact)
            {
                next_mode.set(GameMode::Playing);
            }
        }
        GameMode::Journal => {
            if journal_state.popup.is_some() {
                if keys.just_pressed(KeyCode::Enter)
                    || keys.just_pressed(KeyCode::Space)
                    || keys.just_pressed(settings.keys.pause)
                {
                    journal_state.popup = None;
                    journal_state.dirty = true;
                }
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            let esc_close = keys.just_pressed(KeyCode::Escape);
            #[cfg(target_arch = "wasm32")]
            let esc_close = false;
            if keys.just_pressed(settings.keys.pause)
                || esc_close
                || keys.just_pressed(settings.keys.journal)
            {
                next_mode.set(GameMode::Playing);
                return;
            }
            if journal_state.tab == JournalTab::LifeStory {
                let delta = if keys.just_pressed(KeyCode::ArrowRight)
                    || keys.just_pressed(settings.keys.move_right)
                {
                    1
                } else if keys.just_pressed(KeyCode::ArrowLeft)
                    || keys.just_pressed(settings.keys.move_left)
                {
                    -1
                } else if keys.just_pressed(KeyCode::PageDown) {
                    10
                } else if keys.just_pressed(KeyCode::PageUp) {
                    -10
                } else {
                    0
                };
                if delta != 0 {
                    let next_p = (journal_state.story_page as i32 + delta)
                        .clamp(0, (PAGES_PER_BOOK - 1) as i32) as usize;
                    if next_p != journal_state.story_page {
                        journal_state.story_page = next_p;
                        journal_state.dirty = true;
                        audio.play(&mut commands, &audio.page_turn);
                    }
                } else if keys.just_pressed(KeyCode::Home) && journal_state.story_page != 0 {
                    journal_state.story_page = 0;
                    journal_state.dirty = true;
                    audio.play(&mut commands, &audio.page_turn);
                } else if keys.just_pressed(KeyCode::End)
                    && journal_state.story_page != PAGES_PER_BOOK - 1
                {
                    journal_state.story_page = PAGES_PER_BOOK - 1;
                    journal_state.dirty = true;
                    audio.play(&mut commands, &audio.page_turn);
                }
            }
        }
        GameMode::Pause => {
            if pause_state.popup.is_some() {
                if keys.just_pressed(KeyCode::Enter)
                    || keys.just_pressed(KeyCode::Space)
                    || keys.just_pressed(settings.keys.pause)
                {
                    pause_state.popup = None;
                    pause_state.dirty = true;
                }
                return;
            }
            if let Some(action) = pause_state.listening_for {
                for &(k, _) in BINDABLE_KEYS {
                    if keys.just_pressed(k) {
                        if k == KeyCode::Escape && action != ControlAction::Pause {
                            pause_state.listening_for = None;
                        } else {
                            settings.keys.set(action, k);
                            settings.save();
                            pause_state.listening_for = None;
                        }
                        pause_state.dirty = true;
                        return;
                    }
                }
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            let esc_close = keys.just_pressed(KeyCode::Escape);
            #[cfg(target_arch = "wasm32")]
            let esc_close = false;
            if keys.just_pressed(settings.keys.pause) || esc_close {
                next_mode.set(GameMode::Playing);
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn toss_held_book_into_chasm(
    commands: &mut Commands,
    audio: &AudioBank,
    player: &PlayerState,
    session: &mut GameSession,
    daily_examined: &mut DailyExaminedBooks,
    chunk_mgr: &mut ChunkManager,
    falling_books: &mut FallingBookPool,
) {
    let Some(item) = session.save.in_hand.take() else {
        return;
    };
    daily_examined.set_missing_addr(&item.address, true);
    chunk_mgr.mark_book_chunk_dirty(&item.address.floor, &item.address.gallery);

    let cam_pos = Vec3::new(player.local_x, player.local_y + EYE_HEIGHT, player.local_z);
    let cam_rot = Quat::from_euler(EulerRot::YXZ, player.yaw, player.pitch, 0.0);
    let forward = (cam_rot * -Vec3::Z).normalize_or_zero();

    let (origin, vel) = if player.is_falling {
        (
            cam_pos + forward * 0.45,
            Vec3::new(player.air_vel_x, player.vel_y, player.air_vel_z)
                + forward * 3.4
                + Vec3::new(0.0, 1.3, 0.0),
        )
    } else {
        let inward_x = if player.local_x < 0.0 { 1.0 } else { -1.0 };
        let start_x = if player.local_x.abs() > CHASM_HALF_WIDTH - 0.18 {
            player.local_x.signum() * (CHASM_HALF_WIDTH - 0.24)
        } else {
            player.local_x
        };
        let mut vx = forward.x * 3.8;
        if vx * inward_x < 2.2 {
            vx = inward_x * 2.6;
        }
        (
            Vec3::new(start_x, cam_pos.y - 0.16, player.local_z + forward.z * 0.32),
            Vec3::new(vx, (forward.y * 2.2).clamp(-1.0, 2.2) + 0.8, forward.z * 3.2),
        )
    };

    falling_books.toss_book(origin, vel, cam_rot);
    audio.play(commands, &audio.book_pull);
    sync_player_to_save(player, &mut session.save);
    save_to_disk_async(session.save.clone());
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
    keys: Res<ButtonInput<KeyCode>>,
    mut key_events: EventReader<KeyboardInput>,
    mut settings: ResMut<UserSettings>,
    mut title_state: ResMut<TitleInputState>,
) {
    if *mode.get() != GameMode::Title {
        key_events.clear();
        return;
    }
    if let Some(action) = title_state.listening_for {
        key_events.clear();
        for &(k, _) in BINDABLE_KEYS {
            if keys.just_pressed(k) {
                if k == KeyCode::Escape && action != ControlAction::Pause {
                    title_state.listening_for = None;
                } else {
                    settings.keys.set(action, k);
                    settings.save();
                    title_state.listening_for = None;
                }
                title_state.dirty = true;
                return;
            }
        }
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
                    if (ch.is_ascii_alphanumeric() || ch == '-' || ch == '\'')
                        && title_state.custom_name.len() < 32
                    {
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

#[cfg(not(target_arch = "wasm32"))]
pub fn poll_web_idb_save_system() {}

#[cfg(target_arch = "wasm32")]
pub fn poll_web_idb_save_system(
    mode: Res<State<GameMode>>,
    mut title_state: ResMut<TitleInputState>,
) {
    if title_state.idb_synced || *mode.get() != GameMode::Title {
        return;
    }
    if !crate::save::is_web_save_loaded() {
        return;
    }
    title_state.idb_synced = true;
    if !title_state.has_existing_save {
        if let Some(saved) = load_from_disk() {
            title_state.has_existing_save = true;
            title_state.existing_summary = format!(
                "{} | {}",
                saved.custom_name.as_str(),
                crate::save::format_clock(saved.time_of_day_seconds)
            );
            title_state.dirty = true;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild_active_modal_system(
    mut commands: Commands,
    mode: Res<State<GameMode>>,
    session: Res<GameSession>,
    player: Res<PlayerState>,
    audio: Res<AudioBank>,
    settings: Res<UserSettings>,
    mut title_state: ResMut<TitleInputState>,
    spawn_preset: Res<SpawnPreset>,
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
            spawn_title_modal(&mut commands, &title_state, &settings, *spawn_preset);
        }
        GameMode::BookReader => {
            reader_state.dirty = false;
            spawn_book_reader_modal(&mut commands, &session, &reader_state);
        }
        GameMode::ReturnSlot => {
            slot_state.dirty = false;
            spawn_return_slot_modal(&mut commands, &session, &settings, &slot_state);
        }
        GameMode::Journal => {
            journal_state.dirty = false;
            spawn_journal_modal(&mut commands, &session, &settings, &journal_state);
        }
        GameMode::Pause => {
            pause_state.dirty = false;
            spawn_pause_modal(&mut commands, &session, &player, &audio, &settings, &pause_state);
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
    mode: Res<State<GameMode>>,
    mut q: Query<(&Interaction, &UiAction, &mut BackgroundColor), (Changed<Interaction>, With<Button>)>,
    mut next_mode: ResMut<NextState<GameMode>>,
    mut session: ResMut<GameSession>,
    mut settings: ResMut<UserSettings>,
    mut daily_examined: ResMut<DailyExaminedBooks>,
    mut player: ResMut<PlayerState>,
    mut chunk_mgr: ResMut<ChunkManager>,
    mut falling_books: ResMut<FallingBookPool>,
    mut title_state: ResMut<TitleInputState>,
    spawn_preset: Res<SpawnPreset>,
    mut modals: UiModalStates,
    mut audio: ResMut<AudioBank>,
) {
    let reader_state = &mut modals.reader;
    let slot_state = &mut modals.slot;
    let journal_state = &mut modals.journal;
    let pause_state = &mut modals.pause;
    for (interaction, action, mut bg) in q.iter_mut() {
        let is_invisible_page_turn = matches!(action, UiAction::BookPageDelta(_));
        match *interaction {
            Interaction::Hovered => {
                bg.0 = if is_invisible_page_turn {
                    Color::NONE
                } else {
                    COL_BTN_HOVER
                };
            }
            Interaction::None => {
                bg.0 = if is_invisible_page_turn {
                    Color::NONE
                } else {
                    button_base_color(action)
                };
            }
            Interaction::Pressed => match action.clone() {
                UiAction::RerollSeed => {
                    title_state.seed = generate_random_seed();
                    title_state.dirty = true;
                }
                UiAction::StartNew => {
                    title_state.listening_for = None;
                    let seed = title_state.seed.clone();
                    let story = generate_life_story(&seed, &title_state.custom_name);
                    let engine = BabelLibraryEngine::new(seed.clone(), story, None);
                    let save = SaveData::new_with_spawn(
                        &seed,
                        &engine.life_story.profile.full_name,
                        engine.target_address.clone(),
                        *spawn_preset,
                    );
                    save_to_disk_async(save.clone());
                    session.engine = engine;
                    session.save = save.clone();
                    player.load_from_save(&save);
                    daily_examined.reset_daily_at(&player.floor, &player.gallery);
                    chunk_mgr.clear_all(&mut commands);
                    falling_books.clear();
                    request_web_pointer_lock();
                    next_mode.set(GameMode::Playing);
                }
                UiAction::ResumeSave => {
                    title_state.listening_for = None;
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
                        falling_books.clear();
                        request_web_pointer_lock();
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
                    }
                }
                UiAction::ExportArchiveTxt => {
                    let p = &session.engine.life_story.profile;
                    let filename = format!(
                        "life_story_{}_{}_410x40x80.txt",
                        p.first_name.replace(' ', "_"),
                        p.last_name.replace(' ', "_")
                    );
                    let raw = export_life_story_text(&session.engine.life_story, false);
                    let popup = match write_or_download_text(&filename, &raw) {
                        Ok(location) => ("Life Story Exported".to_string(), location),
                        Err(err) => ("Export Failed".to_string(), err),
                    };
                    if *mode.get() == GameMode::Journal {
                        journal_state.popup = Some(popup);
                        journal_state.dirty = true;
                    } else {
                        pause_state.popup = Some(popup);
                        pause_state.dirty = true;
                    }
                }
                UiAction::DismissPopup => {
                    if *mode.get() == GameMode::Journal {
                        journal_state.popup = None;
                        journal_state.dirty = true;
                    } else {
                        pause_state.popup = None;
                        pause_state.dirty = true;
                    }
                }
                UiAction::CloseToPlay => {
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                    request_web_pointer_lock();
                    next_mode.set(GameMode::Playing);
                }
                UiAction::SubmitSatchel(idx) => {
                    if slot_state.pending_drop.is_some() {
                        continue;
                    }
                    if let Some(item) = session.save.satchel.get(idx).and_then(|s| s.clone()) {
                        // Any volume can be dropped into the slot; it falls in and leaves your satchel,
                        // and acceptance is determined only after it drops down the chute.
                        session.save.remove_satchel_slot(idx);
                        daily_examined.set_missing_addr(&item.address, true);
                        chunk_mgr.mark_book_chunk_dirty(&item.address.floor, &item.address.gallery);
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                        audio.play(&mut commands, &audio.book_pull);
                        slot_state.last_outcome = None;
                        slot_state.pending_drop = Some((
                            item.address,
                            item.spine_text.as_str().to_string(),
                            0.85,
                        ));
                        slot_state.dirty = true;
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
                            reader_state,
                            &mut next_mode,
                            item.address,
                            spine,
                            0,
                        );
                    }
                }
                UiAction::HoldSatchel(idx) => {
                    if session.save.equip_satchel_slot_to_hand(idx) {
                        audio.play(&mut commands, &audio.book_pull);
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                        journal_state.dirty = true;
                    }
                }
                UiAction::ReadHand => {
                    if let Some(item) = session.save.in_hand.clone() {
                        let spine = session.engine.get_book_appearance(&item.address).spine_bytes;
                        open_library_book(
                            &mut commands,
                            &audio,
                            &mut daily_examined,
                            &mut chunk_mgr,
                            reader_state,
                            &mut next_mode,
                            item.address,
                            spine,
                            0,
                        );
                    }
                }
                UiAction::StowHand => {
                    if session.save.stow_hand_to_satchel().is_ok() {
                        audio.play(&mut commands, &audio.book_pull);
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                        journal_state.dirty = true;
                    }
                }
                UiAction::DropHand => {
                    if let Some(item) = session.save.in_hand.take() {
                        daily_examined.set_missing_addr(&item.address, true);
                        chunk_mgr.mark_book_chunk_dirty(&item.address.floor, &item.address.gallery);
                        sync_player_to_save(&player, &mut session.save);
                        save_to_disk_async(session.save.clone());
                        journal_state.dirty = true;
                    }
                }
                UiAction::JournalTab(tab) => {
                    journal_state.tab = tab;
                    journal_state.dirty = true;
                }
                UiAction::JournalStoryPageDelta(d) => {
                    let next_p = (journal_state.story_page as i32 + d)
                        .clamp(0, (PAGES_PER_BOOK - 1) as i32) as usize;
                    if next_p != journal_state.story_page {
                        journal_state.story_page = next_p;
                        journal_state.dirty = true;
                        audio.play(&mut commands, &audio.page_turn);
                    }
                }
                UiAction::JournalStoryPageSet(p) => {
                    let next_p = p.min(PAGES_PER_BOOK - 1);
                    if next_p != journal_state.story_page {
                        journal_state.story_page = next_p;
                        journal_state.dirty = true;
                        audio.play(&mut commands, &audio.page_turn);
                    }
                }
                UiAction::DropSatchel(idx) => {
                    if let Some(item) = session.save.satchel.get(idx).and_then(|s| s.clone()) {
                        daily_examined.set_missing_addr(&item.address, true);
                        chunk_mgr.mark_book_chunk_dirty(&item.address.floor, &item.address.gallery);
                    }
                    session.save.remove_satchel_slot(idx);
                    sync_player_to_save(&player, &mut session.save);
                    save_to_disk_async(session.save.clone());
                    journal_state.dirty = true;
                }
                UiAction::ToggleMute => {
                    audio.muted = !audio.muted;
                    pause_state.dirty = true;
                }
                UiAction::ToggleShowFps => {
                    settings.show_fps = !settings.show_fps;
                    settings.save();
                    pause_state.dirty = true;
                }
                UiAction::SensitivityDelta(d) => {
                    player.sensitivity = (player.sensitivity + d).clamp(0.0008, 0.0050);
                    pause_state.dirty = true;
                }
                UiAction::StartRebind(action) => {
                    if *mode.get() == GameMode::Title {
                        title_state.listening_for = Some(action);
                        title_state.dirty = true;
                    } else {
                        pause_state.listening_for = Some(action);
                        pause_state.dirty = true;
                    }
                }
                UiAction::ResetControls => {
                    settings.keys = KeyBindings::default();
                    settings.save();
                    title_state.listening_for = None;
                    title_state.dirty = true;
                    pause_state.listening_for = None;
                    pause_state.dirty = true;
                }
                UiAction::OpenArchive => {
                    reader_state.archive_mode = true;
                    reader_state.address = None;
                    reader_state.current_page = if *mode.get() == GameMode::Journal {
                        journal_state.story_page
                    } else {
                        0
                    };
                    reader_state.dirty = true;
                    next_mode.set(GameMode::BookReader);
                }
                #[cfg(debug_assertions)]
                UiAction::ToggleRevealCoords => {
                    pause_state.show_coords = !pause_state.show_coords;
                    pause_state.dirty = true;
                }
                #[cfg(debug_assertions)]
                UiAction::TeleportNearTarget => {
                    let t = session.engine.target_address.clone();
                    let arrival_gal = t
                        .gallery
                        .checked_with_offset(-1)
                        .unwrap_or_else(|| t.gallery.with_offset(1));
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
                    falling_books.clear();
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
                    falling_books.clear();
                    title_state.has_existing_save = false;
                    title_state.seed = generate_random_seed();
                    title_state.listening_for = None;
                    title_state.dirty = true;
                    next_mode.set(GameMode::Title);
                }
                UiAction::AscensionContinue => {
                    request_web_pointer_lock();
                    next_mode.set(GameMode::Playing);
                }
            },
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_or_download_text(filename: &str, content: &str) -> Result<String, String> {
    let full_path = std::env::current_dir()
        .map(|d| d.join(filename))
        .unwrap_or_else(|_| std::path::PathBuf::from(filename));
    fs::write(&full_path, content)
        .map(|_| format!("Saved to:\n{}", full_path.display()))
        .map_err(|e| format!("Could not write {}:\n{e}", full_path.display()))
}

#[cfg(target_arch = "wasm32")]
fn write_or_download_text(filename: &str, content: &str) -> Result<String, String> {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return Err("Browser window unavailable.".to_string());
    };
    let Some(document) = window.document() else {
        return Err("Browser document unavailable.".to_string());
    };
    let parts = js_sys::Array::new();
    parts.push(&wasm_bindgen::JsValue::from_str(content));
    let bag = web_sys::BlobPropertyBag::new();
    bag.set_type("text/plain;charset=utf-8");
    let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag) else {
        return Err("Failed to prepare download blob.".to_string());
    };
    let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) else {
        return Err("Failed to create download URL.".to_string());
    };
    let Ok(el) = document.create_element("a") else {
        let _ = web_sys::Url::revoke_object_url(&url);
        return Err("Failed to trigger download.".to_string());
    };
    let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>() else {
        let _ = web_sys::Url::revoke_object_url(&url);
        return Err("Failed to trigger download.".to_string());
    };
    a.set_href(&url);
    a.set_download(filename);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(format!(
        "Downloaded file:\n{filename}\n(Check your browser's Downloads folder.)"
    ))
}

fn spawn_popup_overlay(backdrop: &mut ChildBuilder, title: &str, body: &str) {
    backdrop
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.015, 0.01, 0.008, 0.72)),
        ))
        .with_children(|scrim| {
            scrim
                .spawn((
                    Node {
                        width: Val::Px(560.0),
                        max_width: Val::Percent(92.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        padding: UiRect::all(Val::Px(22.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(COL_PANEL_BG),
                    BorderColor(COL_BRASS),
                ))
                .with_children(|card| {
                    card.spawn((
                        Text::new(title),
                        TextFont {
                            font_size: 18.0,
                            ..default()
                        },
                        TextColor(COL_BRASS),
                    ));
                    card.spawn((
                        Text::new(body),
                        TextFont {
                            font_size: 12.5,
                            ..default()
                        },
                        TextColor(COL_INK_LIGHT),
                    ));
                    card.spawn(Node {
                        justify_content: JustifyContent::FlexEnd,
                        ..default()
                    })
                    .with_children(|row| {
                        spawn_btn(row, "OK", UiAction::DismissPopup, 12.5);
                    });
                });
        });
}

fn button_base_color(action: &UiAction) -> Color {
    match action {
        UiAction::StartNew
        | UiAction::ResumeSave
        | UiAction::CloseToPlay
        | UiAction::SubmitSatchel(_)
        | UiAction::DismissPopup
        | UiAction::AscensionNewLife => COL_BTN_PRIMARY,
        #[cfg(debug_assertions)]
        UiAction::TeleportNearTarget => COL_BTN_PRIMARY,
        UiAction::ResetToTitle
        | UiAction::DropSatchel(_)
        | UiAction::DropHand => COL_BTN_DANGER,
        #[cfg(debug_assertions)]
        UiAction::ToggleRevealCoords => COL_BTN_DANGER,
        UiAction::BookPageDelta(_) => Color::NONE,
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

fn spawn_controls_panel(
    parent: &mut ChildBuilder,
    settings: &UserSettings,
    listening_for: Option<ControlAction>,
) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                padding: UiRect::all(Val::Px(12.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(COL_CARD_BG),
            BorderColor(COL_BORDER),
        ))
        .with_children(|ctrl| {
            ctrl.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|ch| {
                ch.spawn((
                    Text::new("Controls (click a key to rebind)"),
                    TextFont {
                        font_size: 12.5,
                        ..default()
                    },
                    TextColor(COL_BRASS),
                ));
                spawn_btn(ch, "Reset Defaults", UiAction::ResetControls, 10.5);
            });

            ctrl.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(18.0),
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|cols| {
                for chunk in ControlAction::ALL.chunks(5) {
                    cols.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        flex_grow: 1.0,
                        ..default()
                    })
                    .with_children(|col| {
                        for &action in chunk {
                            let is_listening = listening_for == Some(action);
                            let key_label = if is_listening {
                                "Press key...".to_string()
                            } else {
                                key_to_name(settings.keys.get(action)).to_string()
                            };
                            col.spawn(Node {
                                flex_direction: FlexDirection::Row,
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                ..default()
                            })
                            .with_children(|r| {
                                r.spawn((
                                    Text::new(action.label()),
                                    TextFont {
                                        font_size: 11.5,
                                        ..default()
                                    },
                                    TextColor(COL_INK_LIGHT),
                                ));
                                r.spawn((
                                    Button,
                                    UiAction::StartRebind(action),
                                    Node {
                                        min_width: Val::Px(78.0),
                                        padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(if is_listening {
                                        COL_BTN_PRIMARY
                                    } else {
                                        COL_BTN
                                    }),
                                    BorderColor(if is_listening {
                                        COL_BRASS
                                    } else {
                                        COL_BORDER
                                    }),
                                ))
                                .with_children(|b| {
                                    b.spawn((
                                        Text::new(key_label),
                                        TextFont {
                                            font_size: 11.0,
                                            ..default()
                                        },
                                        TextColor(if is_listening {
                                            COL_BRASS
                                        } else {
                                            COL_INK_LIGHT
                                        }),
                                    ));
                                });
                            });
                        }
                    });
                }
            });

            #[cfg(not(target_arch = "wasm32"))]
            let notes = "Mouse: Look around\n\
                 Left Click: Interact, turn book pages, or drop held book into chasm at edge / while falling\n\
                 Right Click: Stow held book to satchel, take shelf book into hand, or close book\n\
                 Clocks above Return Slots show the real-time hour; shelves reset at 06:30";
            #[cfg(target_arch = "wasm32")]
            let notes = "Mouse: Look around (Esc releases browser cursor; click view to re-lock)\n\
                 Left Click: Interact, turn book pages, or drop held book into chasm at edge / while falling\n\
                 Right Click: Stow held book to satchel, take shelf book into hand, or close book\n\
                 Clocks above Return Slots show the real-time hour; shelves reset at 06:30";

            ctrl.spawn((
                Text::new(notes),
                TextFont {
                    font_size: 11.0,
                    ..default()
                },
                TextColor(COL_INK_MUTED),
                Node {
                    margin: UiRect::top(Val::Px(4.0)),
                    ..default()
                },
            ));
        });
}

fn spawn_title_modal(
    commands: &mut Commands,
    state: &TitleInputState,
    settings: &UserSettings,
    spawn_preset: SpawnPreset,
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
            BackgroundColor(Color::srgba(0.03, 0.02, 0.015, 0.55)),
            GlobalZIndex(40),
            ModalRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: Val::Px(720.0),
                    max_width: Val::Percent(95.0),
                    max_height: Val::Percent(94.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(24.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    overflow: Overflow::clip_y(),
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
                        font_size: 30.0,
                        ..default()
                    },
                    TextColor(COL_INK_LIGHT),
                ));
                card.spawn((
                    Text::new(
                        "Somewhere upon these shelves stands a single volume of 410 pages, \
                         40 lines to the page, 80 characters to the line - the exact, word-for-word \
                         story of your life. Find it, drop it into any Return Slot, and your stay ends.",
                    ),
                    TextFont {
                        font_size: 13.0,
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
                    let mut info = format!("Name: {name_display}\nSeed: {}", state.seed);
                    if !spawn_preset.is_default() {
                        info.push_str(&format!("\nNew Game Spawn: {}", spawn_preset.describe()));
                    }
                    box_n.spawn((
                        Text::new(info),
                        TextFont {
                            font_size: 12.5,
                            ..default()
                        },
                        TextColor(COL_INK_LIGHT),
                    ));
                });

                card.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(10.0),
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    if state.has_existing_save {
                        spawn_btn(
                            row,
                            &format!("Resume ({})", state.existing_summary),
                            UiAction::ResumeSave,
                            13.5,
                        );
                    }
                    spawn_btn(row, "Begin", UiAction::StartNew, 13.5);
                    spawn_btn(row, "Reroll Seed", UiAction::RerollSeed, 12.5);
                });

                spawn_controls_panel(card, settings, state.listening_for);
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
    let mut formatted = String::with_capacity(3400);
    for (idx, line) in lines.iter().enumerate() {
        formatted.push_str(line);
        if idx + 1 < LINES_PER_PAGE {
            formatted.push('\n');
        }
    }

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
            BackgroundColor(Color::srgba(0.025, 0.018, 0.012, 0.86)),
            GlobalZIndex(50),
            ModalRoot,
        ))
        .with_children(|backdrop| {
            backdrop
                .spawn((
                    Node {
                        position_type: PositionType::Relative,
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::axes(Val::Px(28.0), Val::Px(22.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        max_height: Val::Percent(96.0),
                        max_width: Val::Percent(96.0),
                        ..default()
                    },
                    BackgroundColor(COL_PAPER_BG),
                    BorderColor(Color::srgb(0.75, 0.66, 0.50)),
                ))
                .with_children(|sheet| {
                    sheet.spawn((
                        Text::new(formatted),
                        TextFont {
                            font_size: 12.5,
                            ..default()
                        },
                        TextColor(COL_PAPER_INK),
                    ));
                    sheet.spawn((
                        Text::new(format!("{}", state.current_page + 1)),
                        TextFont {
                            font_size: 12.0,
                            ..default()
                        },
                        TextColor(Color::srgb(0.42, 0.33, 0.22)),
                    ));
                });

            // Invisible full-screen left & right half click zones (clicking on or outside the page turns it)
            backdrop.spawn((
                Button,
                UiAction::BookPageDelta(-1),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0),
                    top: Val::Percent(0.0),
                    width: Val::Percent(50.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));
            backdrop.spawn((
                Button,
                UiAction::BookPageDelta(1),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    top: Val::Percent(0.0),
                    width: Val::Percent(50.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));
        });
}

fn spawn_return_slot_modal(
    commands: &mut Commands,
    session: &GameSession,
    settings: &UserSettings,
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
                            spawn_btn(
                                h,
                                &format!(
                                    "Close [{} / {}]",
                                    key_to_name(settings.keys.interact),
                                    key_to_name(settings.keys.pause)
                                ),
                                UiAction::CloseToPlay,
                                12.0,
                            );
                        });

                    if let Some((_, spine, _)) = &state.pending_drop {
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
                                        "\"{spine}\" slides down the brass chute..."
                                    )),
                                    TextFont {
                                        font_size: 12.5,
                                        ..default()
                                    },
                                    TextColor(COL_BRASS),
                                ));
                            });
                    } else if let Some(outcome) = &state.last_outcome {
                        panel
                            .spawn((
                                Node {
                                    padding: UiRect::all(Val::Px(12.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(COL_CARD_BG),
                                BorderColor(Color::srgb(0.78, 0.36, 0.28)),
                            ))
                            .with_children(|c| {
                                c.spawn((
                                    Text::new(outcome.clone()),
                                    TextFont {
                                        font_size: 12.5,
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
    settings: &UserSettings,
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
                        width: Val::Px(820.0),
                        max_width: Val::Percent(96.0),
                        max_height: Val::Percent(95.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::all(Val::Px(18.0)),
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
                                Text::new("Life Story & Satchel"),
                                TextFont {
                                    font_size: 20.0,
                                    ..default()
                                },
                                TextColor(COL_BRASS),
                            ));
                            spawn_btn(
                                h,
                                &format!(
                                    "Close [{} / {}]",
                                    key_to_name(settings.keys.journal),
                                    key_to_name(settings.keys.pause)
                                ),
                                UiAction::CloseToPlay,
                                12.0,
                            );
                        });

                    panel
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|tabs| {
                            spawn_btn(
                                tabs,
                                "Life Story (410 Pages)",
                                UiAction::JournalTab(JournalTab::LifeStory),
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
                        JournalTab::LifeStory => {
                            let page_idx = state.story_page.min(PAGES_PER_BOOK - 1);
                            let lines = split_page_lines(&session.engine.life_story.pages[page_idx]);
                            let mut formatted = String::with_capacity(3400);
                            for (idx, line) in lines.iter().enumerate() {
                                formatted.push_str(line);
                                if idx + 1 < LINES_PER_PAGE {
                                    formatted.push('\n');
                                }
                            }

                            panel
                                .spawn(Node {
                                    flex_direction: FlexDirection::Row,
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    flex_wrap: FlexWrap::Wrap,
                                    column_gap: Val::Px(6.0),
                                    row_gap: Val::Px(6.0),
                                    ..default()
                                })
                                .with_children(|nav| {
                                    nav.spawn(Node {
                                        column_gap: Val::Px(5.0),
                                        align_items: AlignItems::Center,
                                        ..default()
                                    })
                                    .with_children(|pg| {
                                        spawn_btn(pg, "|<", UiAction::JournalStoryPageSet(0), 11.0);
                                        spawn_btn(
                                            pg,
                                            "-10",
                                            UiAction::JournalStoryPageDelta(-10),
                                            11.0,
                                        );
                                        spawn_btn(
                                            pg,
                                            "Prev",
                                            UiAction::JournalStoryPageDelta(-1),
                                            11.0,
                                        );
                                        pg.spawn((
                                            Text::new(format!(
                                                "Page {} / {}",
                                                page_idx + 1,
                                                PAGES_PER_BOOK
                                            )),
                                            TextFont {
                                                font_size: 11.5,
                                                ..default()
                                            },
                                            TextColor(COL_BRASS),
                                            Node {
                                                margin: UiRect::axes(Val::Px(6.0), Val::Px(0.0)),
                                                ..default()
                                            },
                                        ));
                                        spawn_btn(
                                            pg,
                                            "Next",
                                            UiAction::JournalStoryPageDelta(1),
                                            11.0,
                                        );
                                        spawn_btn(
                                            pg,
                                            "+10",
                                            UiAction::JournalStoryPageDelta(10),
                                            11.0,
                                        );
                                        spawn_btn(
                                            pg,
                                            ">|",
                                            UiAction::JournalStoryPageSet(PAGES_PER_BOOK - 1),
                                            11.0,
                                        );
                                    });

                                    nav.spawn(Node {
                                        column_gap: Val::Px(6.0),
                                        ..default()
                                    })
                                    .with_children(|acts| {
                                        spawn_btn(
                                            acts,
                                            "Full-Screen Reader",
                                            UiAction::OpenArchive,
                                            11.0,
                                        );
                                        spawn_btn(
                                            acts,
                                            "Export .txt",
                                            UiAction::ExportArchiveTxt,
                                            11.0,
                                        );
                                    });
                                });

                            panel
                                .spawn((
                                    Node {
                                        align_self: AlignSelf::Center,
                                        padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(COL_PAPER_BG),
                                    BorderColor(Color::srgb(0.75, 0.66, 0.50)),
                                ))
                                .with_children(|sheet| {
                                    sheet.spawn((
                                        Text::new(formatted),
                                        TextFont {
                                            font_size: 11.0,
                                            ..default()
                                        },
                                        TextColor(COL_PAPER_INK),
                                    ));
                                });
                        }
                        JournalTab::Satchel => {
                            if let Some(held) = &session.save.in_hand {
                                panel
                                    .spawn((
                                        Node {
                                            justify_content: JustifyContent::SpaceBetween,
                                            align_items: AlignItems::Center,
                                            padding: UiRect::all(Val::Px(10.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(COL_CARD_BG),
                                        BorderColor(COL_BRASS),
                                    ))
                                    .with_children(|row| {
                                        row.spawn((
                                            Text::new(format!(
                                                "In Hands: \"{}\" | {}",
                                                held.spine_text.as_str(),
                                                held.address.format_local()
                                            )),
                                            TextFont {
                                                font_size: 11.5,
                                                ..default()
                                            },
                                            TextColor(COL_BRASS),
                                        ));
                                        row.spawn(Node {
                                            column_gap: Val::Px(6.0),
                                            ..default()
                                        })
                                        .with_children(|btns| {
                                            spawn_btn(btns, "Open", UiAction::ReadHand, 11.0);
                                            if session.save.satchel_count() < MAX_SATCHEL_SIZE {
                                                spawn_btn(btns, "Stow", UiAction::StowHand, 11.0);
                                            }
                                            spawn_btn(btns, "Discard", UiAction::DropHand, 11.0);
                                        });
                                    });
                            }

                            if session.save.satchel_count() == 0 && session.save.in_hand.is_none() {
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
                                                    "\"{}\" | {}",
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
                                                spawn_btn(
                                                    btns,
                                                    "Hold",
                                                    UiAction::HoldSatchel(i),
                                                    11.0,
                                                );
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

            if let Some((ref title, ref body)) = state.popup {
                spawn_popup_overlay(backdrop, title, body);
            }
        });
}

fn spawn_pause_modal(
    commands: &mut Commands,
    session: &GameSession,
    player: &PlayerState,
    audio: &AudioBank,
    settings: &UserSettings,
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
                        width: Val::Px(720.0),
                        max_width: Val::Percent(95.0),
                        max_height: Val::Percent(94.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(10.0),
                        padding: UiRect::all(Val::Px(20.0)),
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
                                Text::new(format!(
                                    "Menu & Archive\nSeed: {}",
                                    session.save.world_seed.as_str()
                                )),
                                TextFont {
                                    font_size: 16.0,
                                    ..default()
                                },
                                TextColor(COL_BRASS),
                            ));
                            spawn_btn(
                                h,
                                &format!("Resume [{}]", key_to_name(settings.keys.pause)),
                                UiAction::CloseToPlay,
                                12.0,
                            );
                        });

                    panel
                        .spawn(Node {
                            column_gap: Val::Px(8.0),
                            align_items: AlignItems::Center,
                            flex_wrap: FlexWrap::Wrap,
                            row_gap: Val::Px(6.0),
                            ..default()
                        })
                        .with_children(|row| {
                            spawn_btn(
                                row,
                                if audio.muted {
                                    "Audio: Muted"
                                } else {
                                    "Audio: On"
                                },
                                UiAction::ToggleMute,
                                11.5,
                            );
                            spawn_btn(
                                row,
                                if settings.show_fps {
                                    "FPS Counter: On"
                                } else {
                                    "FPS Counter: Off"
                                },
                                UiAction::ToggleShowFps,
                                11.5,
                            );
                            spawn_btn(row, "Sens -", UiAction::SensitivityDelta(-0.0004), 11.5);
                            row.spawn((
                                Text::new(format!("Look: {:.1}", player.sensitivity * 1000.0)),
                                TextFont {
                                    font_size: 11.5,
                                    ..default()
                                },
                                TextColor(COL_INK_LIGHT),
                            ));
                            spawn_btn(row, "Sens +", UiAction::SensitivityDelta(0.0004), 11.5);
                            spawn_btn(row, "Save Now", UiAction::SaveNow, 11.5);
                        });

                    // Rebindable Controls panel - shared with the start screen
                    spawn_controls_panel(panel, settings, state.listening_for);

                    #[cfg(debug_assertions)]
                    let (archive_bg, archive_border, archive_title, archive_title_col) = (
                        Color::srgba(0.18, 0.09, 0.07, 0.88),
                        Color::srgba(0.78, 0.36, 0.28, 0.65),
                        "Life Story Archive & Coordinate Oracle (Debug)",
                        Color::srgb(0.95, 0.70, 0.64),
                    );
                    #[cfg(not(debug_assertions))]
                    let (archive_bg, archive_border, archive_title, archive_title_col) = (
                        COL_CARD_BG,
                        COL_BORDER,
                        "Life Story Archive",
                        COL_BRASS,
                    );

                    panel
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(8.0),
                                padding: UiRect::all(Val::Px(12.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundColor(archive_bg),
                            BorderColor(archive_border),
                        ))
                        .with_children(|sp| {
                            sp.spawn((
                                Text::new(archive_title),
                                TextFont {
                                    font_size: 13.0,
                                    ..default()
                                },
                                TextColor(archive_title_col),
                            ));
                            sp.spawn(Node {
                                column_gap: Val::Px(8.0),
                                flex_wrap: FlexWrap::Wrap,
                                row_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|btns| {
                                spawn_btn(
                                    btns,
                                    "Read 410-Page Life Story",
                                    UiAction::OpenArchive,
                                    11.5,
                                );
                                spawn_btn(
                                    btns,
                                    "Export .txt",
                                    UiAction::ExportArchiveTxt,
                                    11.5,
                                );
                                #[cfg(debug_assertions)]
                                spawn_btn(
                                    btns,
                                    if state.show_coords {
                                        "Hide Coordinates"
                                    } else {
                                        "Reveal True Coordinates"
                                    },
                                    UiAction::ToggleRevealCoords,
                                    11.5,
                                );
                            });

                            #[cfg(debug_assertions)]
                            if state.show_coords {
                                sp.spawn((
                                    Text::new(session.engine.target_address.format_oracle_preview()),
                                    TextFont {
                                        font_size: 11.0,
                                        ..default()
                                    },
                                    TextColor(COL_BRASS),
                                ));
                                spawn_btn(
                                    sp,
                                    "Teleport 1 Gallery Away (Debug / Witness Ending)",
                                    UiAction::TeleportNearTarget,
                                    11.5,
                                );
                            }
                        });

                    panel
                        .spawn(Node {
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        })
                        .with_children(|foot| {
                            spawn_btn(foot, "Start Over", UiAction::ResetToTitle, 11.5);
                            spawn_btn(foot, "Return to the Library", UiAction::CloseToPlay, 11.5);
                        });
                });

            if let Some((ref title, ref body)) = state.popup {
                spawn_popup_overlay(backdrop, title, body);
            }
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
