mod audio;
mod babel;
mod constants;
mod coord;
mod prng;
mod save;
mod settings;
mod story;
mod ui;
#[cfg(test)]
mod word_scanner;
mod world;

use crate::audio::setup_audio_bank;
use crate::babel::BabelLibraryEngine;
use crate::prng::generate_random_seed;
use crate::save::{format_clock, load_from_disk, SaveData, SpawnPreset};
use crate::settings::UserSettings;
use crate::story::generate_life_story;
use crate::ui::{
    despawn_modals, gameplay_input_system, modal_button_system, poll_web_idb_save_system,
    rebuild_active_modal_system, setup_hud, tick_return_slot_drop_system, title_typing_system,
    update_hud_system, update_web_virtual_cursor_system, BookReaderState, JournalUiState,
    PauseUiState, ReturnSlotState, TitleInputState, WebVirtualCursor,
};
use crate::world::{
    day_night_and_time_system, frame_pacer_system, player_movement_system, raycast_hover_system,
    setup_world_scene, stream_chunks_system, sync_cursor_grab_system, update_analog_clocks_system,
    update_held_and_falling_books_system, update_refresh_rate_cap_system, ChunkManager,
    CursorReleaseState, DailyExaminedBooks, FadePhase, FallingBookPool, FramePacer, GameMode,
    GameSession, PendingFadeAction, PlayerState,
};
use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
fn parse_cli_spawn() -> SpawnPreset {
    let mut args = std::env::args().skip(1);
    let mut preset = SpawnPreset::default();

    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!("A Short Stay in a Library");
            println!();
            println!("USAGE:");
            println!("  a_short_stay_in_a_library [--spawn <location>]");
            println!();
            println!("OPTIONS:");
            println!("  --spawn <loc>   Override starting location when beginning a new game.");
            println!("                  Values: bottom, top, north, south, west, east, center");
            println!("                  Aliases: north-end, south-end, west-wing, east-wing");
            println!("                  Combine any with commas or hyphens, e.g.:");
            println!("                    --spawn bottom");
            println!("                    --spawn top");
            println!("                    --spawn north");
            println!("                    --spawn south");
            println!("                    --spawn bottom,north");
            println!("                    --spawn top-south");
            std::process::exit(0);
        } else if let Some(val) = arg.strip_prefix("--spawn=") {
            match SpawnPreset::parse(val) {
                Ok(p) => preset = p,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(2);
                }
            }
        } else if arg == "--spawn" {
            let Some(val) = args.next() else {
                eprintln!("Error: --spawn requires a value (e.g. bottom, top, north, south)");
                std::process::exit(2);
            };
            match SpawnPreset::parse(&val) {
                Ok(p) => preset = p,
                Err(e) => {
                    eprintln!("Error: {e}");
                    std::process::exit(2);
                }
            }
        }
    }

    preset
}

#[cfg(target_arch = "wasm32")]
fn parse_cli_spawn() -> SpawnPreset {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("spawn"))
        .and_then(|val| SpawnPreset::parse(&val).ok())
        .unwrap_or_default()
}

fn main() {
    let spawn_preset = parse_cli_spawn();
    let user_settings = UserSettings::load();
    let existing = load_from_disk();
    let (preview_seed, preview_name, preview_target, has_existing, existing_summary) =
        if let Some(ref s) = existing {
            (
                s.world_seed.as_str().to_string(),
                s.custom_name.as_str().to_string(),
                Some(s.target_address.clone()),
                true,
                format!(
                    "{} | {}",
                    s.custom_name.as_str(),
                    format_clock(s.time_of_day_seconds)
                ),
            )
        } else {
            (generate_random_seed(), String::new(), None, false, String::new())
        };

    let preview_story = generate_life_story(&preview_seed, &preview_name);
    let engine = BabelLibraryEngine::new(preview_seed.clone(), preview_story, preview_target);
    let initial_save = existing.unwrap_or_else(|| {
        SaveData::new_with_spawn(
            &preview_seed,
            &engine.life_story.profile.full_name,
            engine.target_address.clone(),
            spawn_preset,
        )
    });

    let default_plugins = DefaultPlugins
        .set(bevy::asset::AssetPlugin {
            meta_check: bevy::asset::AssetMetaCheck::Never,
            ..default()
        })
        .set(WindowPlugin {
            primary_window: Some(Window {
                title: "A Short Stay in a Library".to_string(),
                resolution: (1280.0_f32, 800.0_f32).into(),
                present_mode: bevy::window::PresentMode::AutoVsync,
                canvas: Some("#bevy-canvas".to_string()),
                fit_canvas_to_parent: true,
                prevent_default_event_handling: true,
                ..default()
            }),
            ..default()
        });
    #[cfg(target_arch = "wasm32")]
    let default_plugins = default_plugins.disable::<bevy::audio::AudioPlugin>();

    App::new()
        .add_plugins((default_plugins, FrameTimeDiagnosticsPlugin::default()))
        .init_state::<GameMode>()
        .insert_resource(ClearColor(Color::srgb(0.85, 0.80, 0.72)))
        .insert_resource(spawn_preset)
        .insert_resource(user_settings)
        .insert_resource(GameSession {
            engine,
            save: initial_save,
            autosave_timer: 0.0,
            toast_message: None,
            fade_alpha: 0.0,
            fade_is_death: false,
            fade_phase: FadePhase::None,
        })
        .insert_resource(DailyExaminedBooks::default())
        .insert_resource(PendingFadeAction {
            action: None,
            hold_timer: 0.0,
        })
        .insert_resource(PlayerState::default())
        .insert_resource(ChunkManager::default())
        .insert_resource(FallingBookPool::default())
        .insert_resource(CursorReleaseState::default())
        .insert_resource(FramePacer::default())
        .insert_resource(TitleInputState {
            custom_name: String::new(),
            seed: generate_random_seed(),
            has_existing_save: has_existing,
            existing_summary,
            #[cfg(target_arch = "wasm32")]
            idb_synced: has_existing,
            listening_for: None,
            dirty: true,
        })
        .insert_resource(BookReaderState::default())
        .insert_resource(ReturnSlotState::default())
        .insert_resource(JournalUiState::default())
        .insert_resource(PauseUiState::default())
        .insert_resource(WebVirtualCursor::default())
        .add_systems(Startup, (setup_world_scene, setup_audio_bank, setup_hud))
        .add_systems(OnEnter(GameMode::Playing), despawn_modals)
        .add_systems(
            Update,
            (
                (
                    update_refresh_rate_cap_system,
                    sync_cursor_grab_system,
                    player_movement_system,
                    stream_chunks_system,
                    day_night_and_time_system,
                    update_analog_clocks_system,
                    update_held_and_falling_books_system,
                    tick_return_slot_drop_system,
                )
                    .chain(),
                (
                    raycast_hover_system,
                    gameplay_input_system,
                    title_typing_system,
                    poll_web_idb_save_system,
                    rebuild_active_modal_system,
                    update_web_virtual_cursor_system,
                    modal_button_system,
                    update_hud_system,
                )
                    .chain(),
            )
                .chain(),
        )
        .add_systems(Last, frame_pacer_system)
        .run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{
        split_page_lines, BookAddress, Wing, ALPHABET, CHARS_PER_BOOK, CHARS_PER_LINE,
        CHARS_PER_PAGE, LINES_PER_PAGE, PAGES_PER_BOOK,
    };
    use crate::coord::{LibraryAxis, AXIS_LIMBS};
    use crate::save::{
        compute_bed_wake_time, crossed_dawn_reset, get_daylight_factor, is_library_dark,
        next_morning_time, SavedPosition, SpawnCorridor, SpawnPreset, SpawnVertical,
        MORNING_SECONDS, SECONDS_PER_DAY, STATIC_SAVE_FILE_BYTES,
    };
    use crate::story::{export_life_story_text, verify_life_story};
    use crate::word_scanner::scan_accidental_words;
    use crate::world::DAILY_EXAMINED_CAP;

    #[test]
    fn library_axis_covers_entire_95_to_1312000_space_with_static_size_and_exact_wrapping() {
        // 2 axes * 67,342 limbs * 64 bits + log2(1,280 * 25) > 1,312,000 * log2(95)
        let total_addressable_bits =
            (AXIS_LIMBS as f64) * 64.0 * 2.0 + (1280.0_f64 * 25.0).log2();
        let required_babel_bits = (CHARS_PER_BOOK as f64) * (ALPHABET.len() as f64).log2();
        assert_eq!(ALPHABET.len(), 95);
        assert!(total_addressable_bits > required_babel_bits);

        // Exact carry/borrow wrapping around 0 <-> 5 * 2^4,309,888 - 1
        let mut a = LibraryAxis::zero();
        a.add_i64(-1);
        assert_eq!(a.signed_diff_from(&LibraryAxis::zero()), Some(-1));
        assert_eq!(a.chunk_low64(), u64::MAX);
        assert_eq!(a.in_chunk_offset(), 3);
        a.add_i64(1);
        assert_eq!(a, LibraryAxis::zero());
        assert_eq!(a.mod5(), 0);

        // mod5 consistency across positive and negative steps
        let mut b = LibraryAxis::zero();
        b.add_i64(17);
        assert_eq!(b.mod5(), 2);
        b.add_i64(-22);
        assert_eq!(b.mod5(), 0);
        assert!(b.is_kiosk());

        // Binary save format has strictly constant static byte size regardless of state
        let story = generate_life_story("static-save-1", "soren");
        let engine = BabelLibraryEngine::new("static-save-1".into(), story, None);
        let save = SaveData::new("static-save-1", "soren", engine.target_address.clone());
        let mut buf = Vec::new();
        save.write_binary(&mut buf).unwrap();
        assert_eq!(buf.len(), STATIC_SAVE_FILE_BYTES);

        let restored = SaveData::read_binary(&mut &buf[..]).unwrap();
        assert_eq!(restored.target_address, save.target_address);
        assert_eq!(restored.position.floor, save.position.floor);
    }

    #[test]
    fn library_boundaries_clamp_cleanly_and_spawn_presets_parse() {
        let mut bottom = LibraryAxis::zero();
        assert!(bottom.is_min());
        assert!(!bottom.is_max());
        assert_eq!(bottom.dist_from_min(), Some(0));
        assert_eq!(bottom.dist_from_max(), None);
        assert!(!bottom.is_valid_offset(-1));
        assert!(bottom.is_valid_offset(1));
        assert_eq!(bottom.saturating_add_i64(-10), 0);
        assert!(bottom.is_min());

        let mut top = LibraryAxis::max_value();
        assert!(top.is_max());
        assert!(!top.is_min());
        assert_eq!(top.dist_from_max(), Some(0));
        assert_eq!(top.dist_from_min(), None);
        assert!(!top.is_valid_offset(1));
        assert!(top.is_valid_offset(-1));
        assert_eq!(top.saturating_add_i64(10), 0);
        assert!(top.is_max());
        assert_eq!(top.saturating_add_i64(-3), -3);
        assert_eq!(top.dist_from_max(), Some(3));

        let mid = LibraryAxis::midpoint_kiosk();
        assert!(mid.is_kiosk());
        assert_eq!(mid.dist_from_min(), None);
        assert_eq!(mid.dist_from_max(), None);

        let p_bn = SpawnPreset::parse("bottom,north-end").unwrap();
        assert_eq!(p_bn.vertical, SpawnVertical::Bottom);
        assert_eq!(p_bn.corridor, SpawnCorridor::North);
        let pos_bn = SavedPosition::from_spawn_preset(p_bn);
        assert!(pos_bn.floor.is_min());
        assert!(pos_bn.gallery.is_min());

        let p_ts = SpawnPreset::parse("top-south-east").unwrap();
        assert_eq!(p_ts.vertical, SpawnVertical::Top);
        assert_eq!(p_ts.corridor, SpawnCorridor::South);
        assert_eq!(p_ts.wing, Some(Wing::East));
        let pos_ts = SavedPosition::from_spawn_preset(p_ts);
        assert!(pos_ts.floor.is_max());
        assert!(pos_ts.gallery.is_max());
        assert_eq!(pos_ts.wing, Wing::East);

        assert!(SpawnPreset::parse("invalid-place").is_err());
    }

    #[test]
    fn daily_examined_books_is_bounded_and_resets_daily() {
        let origin_f = LibraryAxis::zero();
        let origin_g = LibraryAxis::zero();
        let mut daily = DailyExaminedBooks::default();
        daily.reset_daily_at(&origin_f, &origin_g);

        for i in 0..(DAILY_EXAMINED_CAP + 40) {
            let addr = BookAddress {
                floor: origin_f.clone(),
                gallery: origin_g.with_offset(i as i64),
                wing: Wing::West,
                bookcase: 0,
                shelf: 0,
                volume: 0,
            };
            daily.mark_addr(&addr);
        }
        assert!(daily.contains_rel(0, (DAILY_EXAMINED_CAP + 39) as i64, Wing::West, 0, 0, 0));
        let taken_addr = BookAddress {
            floor: origin_f.clone(),
            gallery: origin_g.with_offset((DAILY_EXAMINED_CAP + 39) as i64),
            wing: Wing::West,
            bookcase: 0,
            shelf: 0,
            volume: 0,
        };
        assert!(daily.set_missing_addr(&taken_addr, true));
        assert_eq!(
            daily.state_rel(0, (DAILY_EXAMINED_CAP + 39) as i64, Wing::West, 0, 0, 0),
            Some(true)
        );
        assert!(daily.reset_daily_at(&origin_f, &origin_g));
        assert!(!daily.contains_rel(0, (DAILY_EXAMINED_CAP + 39) as i64, Wing::West, 0, 0, 0));
    }

    #[test]
    fn pregenerated_life_story_is_exact_410_by_40_by_80_and_95_char_alphabet() {
        let story = generate_life_story("amber-corridor-1042", "Soren Lindholm");
        let check = verify_life_story(&story);

        assert!(check.valid);
        assert_eq!(check.page_count, 410);
        assert_eq!(check.total_chars, 1_312_000);
        assert_eq!(check.invalid_char_count, 0);
        assert_eq!(check.bad_length_pages, 0);
        assert_eq!(check.unique_pages, 410);
        assert!(story.word_count > 100_000);

        for pg in &story.pages {
            let lines = split_page_lines(pg);
            assert_eq!(lines.len(), LINES_PER_PAGE);
            for line in lines {
                assert_eq!(line.len(), CHARS_PER_LINE);
            }
        }

        assert!(story.pages[0].contains("Soren Lindholm"));
        let tail = format!("{}{}", story.pages[408], story.pages[409]);
        assert!(tail.contains("Soren Lindholm"));
        assert!(tail.contains("End of the Book of Life"));
    }

    #[test]
    fn life_story_is_deterministic_and_exports_exact_lines() {
        let a = generate_life_story("cedar-glass-7777", "Clara Mercer");
        let b = generate_life_story("cedar-glass-7777", "Clara Mercer");
        assert_eq!(a.profile.full_name, b.profile.full_name);
        assert_eq!(a.pages[0], b.pages[0]);
        assert_eq!(a.pages[205], b.pages[205]);
        assert_eq!(a.pages[409], b.pages[409]);

        let raw = export_life_story_text(&a, false);
        let lines: Vec<&str> = raw.split('\n').collect();
        assert_eq!(lines.len(), PAGES_PER_BOOK * LINES_PER_PAGE);
        for line in lines {
            assert_eq!(line.len(), CHARS_PER_LINE);
        }
    }

    #[test]
    fn babel_engine_places_life_story_and_evaluates_submissions() {
        let story = generate_life_story("vesper-folio-9911", "Arthur Keller");
        let engine = BabelLibraryEngine::new("vesper-folio-9911".into(), story.clone(), None);
        let t = engine.target_address.clone();

        assert_eq!(engine.get_page(&t, 0), story.pages[0]);
        assert_eq!(engine.get_page(&t, 409), story.pages[409]);

        let mut neighbor = t.clone();
        neighbor.volume = (neighbor.volume + 1) % 32;
        assert_ne!(engine.get_page(&neighbor, 0), story.pages[0]);
        assert_eq!(engine.get_page(&neighbor, 0).len(), CHARS_PER_PAGE);

        let origin = BookAddress::zero();
        let p0 = engine.get_page(&origin, 0);
        assert_eq!(p0, engine.get_page(&origin, 0));
        assert_ne!(p0, engine.get_page(&origin, 1));
        for &b in p0.as_bytes() {
            assert!(ALPHABET.contains(&b));
        }

        let reject = engine.evaluate_submission(&origin);
        assert!(!reject.is_match);
        assert_eq!(reject.total_chars, CHARS_PER_BOOK);
        // Expected random match rate for 95-char alphabet is 1/95 ≈ 1.05%
        assert!(reject.match_percent > 0.85 && reject.match_percent < 1.25);
        assert!(reject.first_mismatch.is_some());

        let accept = engine.evaluate_submission(&t);
        assert!(accept.is_match);
        assert_eq!(accept.matched_chars, CHARS_PER_BOOK);
        assert_eq!(accept.match_percent, 100.0);
    }

    #[test]
    fn day_night_cycle_wraps_modulo_24h_and_never_overflows() {
        assert_eq!(get_daylight_factor(10.0 * 3600.0), 1.0);
        assert!(!is_library_dark(10.0 * 3600.0));

        let late_night = 23.5 * 3600.0;
        assert_eq!(get_daylight_factor(late_night), 0.0);
        assert!(is_library_dark(late_night));

        let (wake_dark, was_dark) = compute_bed_wake_time(late_night);
        assert!(was_dark);
        assert_eq!(wake_dark, 6.5 * 3600.0);
        assert_eq!(get_daylight_factor(wake_dark), 1.0);
        assert!((0.0..SECONDS_PER_DAY).contains(&wake_dark));

        let (wake_day, was_dark_day) = compute_bed_wake_time(10.0 * 3600.0);
        assert!(!was_dark_day);
        assert_eq!(wake_day, 6.5 * 3600.0);

        let (wake_afternoon, _) = compute_bed_wake_time(17.25 * 3600.0);
        assert_eq!(wake_afternoon, 6.5 * 3600.0);

        let after_death = next_morning_time();
        assert_eq!(get_daylight_factor(after_death), 1.0);
        assert!((0.0..SECONDS_PER_DAY).contains(&after_death));

        // 06:30 dawn blackout triggers once when crossing MORNING_SECONDS and never re-triggers
        assert!(crossed_dawn_reset(
            MORNING_SECONDS - 0.05,
            MORNING_SECONDS + 0.02
        ));
        assert!(!crossed_dawn_reset(
            MORNING_SECONDS,
            MORNING_SECONDS + 0.05
        ));
        assert!(!crossed_dawn_reset(
            SECONDS_PER_DAY - 0.05,
            SECONDS_PER_DAY + 0.05
        ));

        // Daily reset clears active falling books so they cannot be caught after dying/resetting
        let mut pool = FallingBookPool::default();
        pool.toss_book(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Quat::IDENTITY);
        assert!(pool.slots.iter().any(|s| s.active));
        pool.clear();
        assert!(pool.slots.iter().all(|s| !s.active));
    }

    #[test]
    fn accidental_word_scanner_finds_delimited_words() {
        let sample = format!("{:<3200}", "xqzw light.zzq ,hell, abcd library  zz");
        let hits = scan_accidental_words(&sample);
        assert!(hits.contains(&"light".to_string()));
        assert!(hits.contains(&"hell".to_string()));
        assert!(hits.contains(&"library".to_string()));
    }

    #[test]
    fn user_settings_default_fps_off_and_keybinds_rebind_cleanly() {
        use crate::settings::{key_to_name, name_to_key, ControlAction, UserSettings};

        let mut s = UserSettings::default();
        assert!(!s.show_fps);
        assert_eq!(s.keys.get(ControlAction::Jump), KeyCode::Space);
        assert_eq!(s.keys.get(ControlAction::TakeBook), KeyCode::KeyT);

        s.keys.set(ControlAction::Jump, KeyCode::KeyF);
        assert_eq!(s.keys.get(ControlAction::Jump), KeyCode::KeyF);
        assert_eq!(name_to_key(key_to_name(KeyCode::KeyF)), Some(KeyCode::KeyF));
        assert_eq!(name_to_key(key_to_name(KeyCode::ShiftLeft)), Some(KeyCode::ShiftLeft));
    }

    #[test]
    fn hand_slot_and_satchel_stow_and_serialize_at_static_size() {
        use crate::save::{FixedStr, SatchelBook, MAX_SATCHEL_SIZE};

        let story = generate_life_story("hand-test-1", "soren");
        let engine = BabelLibraryEngine::new("hand-test-1".into(), story, None);
        let mut save = SaveData::new("hand-test-1", "soren", engine.target_address.clone());

        let make_book = |v: u8| SatchelBook {
            address: BookAddress {
                floor: LibraryAxis::midpoint_kiosk(),
                gallery: LibraryAxis::midpoint_kiosk(),
                wing: Wing::West,
                bookcase: 0,
                shelf: 0,
                volume: v,
            },
            spine_text: FixedStr::from_str_trunc("test"),
        };

        // Taking a 1st book puts it in hand; taking a 2nd stows the 1st into satchel
        assert!(save.take_into_hand(make_book(0)));
        assert_eq!(save.in_hand.as_ref().unwrap().address.volume, 0);
        assert_eq!(save.satchel_count(), 0);

        for v in 1..=MAX_SATCHEL_SIZE as u8 {
            assert!(save.take_into_hand(make_book(v)));
        }
        assert_eq!(save.satchel_count(), MAX_SATCHEL_SIZE);
        assert_eq!(save.in_hand.as_ref().unwrap().address.volume, MAX_SATCHEL_SIZE as u8);
        // Satchel full -> stowing fails and keeps book in hand
        assert!(save.stow_hand_to_satchel().is_err());
        assert!(save.in_hand.is_some());

        let mut buf = Vec::new();
        save.write_binary(&mut buf).unwrap();
        assert_eq!(buf.len(), STATIC_SAVE_FILE_BYTES);
        let restored = SaveData::read_binary(&mut &buf[..]).unwrap();
        assert_eq!(restored.in_hand, save.in_hand);
        assert_eq!(restored.satchel, save.satchel);
    }
}
