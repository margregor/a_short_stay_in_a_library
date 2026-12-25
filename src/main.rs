mod audio;
mod babel;
mod constants;
mod coord;
mod prng;
mod save;
mod story;
mod ui;
mod word_scanner;
mod world;

use crate::audio::setup_audio_bank;
use crate::babel::BabelLibraryEngine;
use crate::prng::generate_random_seed;
use crate::save::{format_clock, load_from_disk, SaveData};
use crate::story::generate_life_story;
use crate::ui::{
    despawn_modals, gameplay_input_system, modal_button_system, rebuild_active_modal_system,
    setup_hud, title_typing_system, update_hud_system, BookReaderState, JournalUiState,
    PauseUiState, ReturnSlotState, TitleInputState,
};
use crate::world::{
    day_night_and_time_system, frame_pacer_system, player_movement_system, raycast_hover_system,
    setup_world_scene, stream_chunks_system, sync_cursor_grab_system,
    update_refresh_rate_cap_system, ChunkManager, CursorReleaseState, DailyExaminedBooks,
    FadePhase, FramePacer, GameMode, GameSession, PendingFadeAction, PlayerState,
};
use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;

fn main() {
    let existing = load_from_disk();
    let (preview_seed, preview_name, preview_target, has_existing, existing_summary) =
        if let Some(ref s) = existing {
            (
                s.world_seed.as_str().to_string(),
                s.custom_name.as_str().to_string(),
                Some(s.target_address.clone()),
                true,
                format!(
                    "{} · {}",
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
        SaveData::new(
            &preview_seed,
            &engine.life_story.profile.full_name,
            engine.target_address.clone(),
        )
    });

    App::new()
        .add_plugins((
            DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "A Short Stay in a Library".to_string(),
                    resolution: (1280.0_f32, 800.0_f32).into(),
                    present_mode: bevy::window::PresentMode::AutoVsync,
                    ..default()
                }),
                ..default()
            }),
            FrameTimeDiagnosticsPlugin::default(),
        ))
        .init_state::<GameMode>()
        .insert_resource(ClearColor(Color::srgb(0.85, 0.80, 0.72)))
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
        .insert_resource(CursorReleaseState::default())
        .insert_resource(FramePacer::default())
        .insert_resource(TitleInputState {
            custom_name: String::new(),
            seed: generate_random_seed(),
            has_existing_save: has_existing,
            existing_summary,
            dirty: true,
        })
        .insert_resource(BookReaderState::default())
        .insert_resource(ReturnSlotState::default())
        .insert_resource(JournalUiState::default())
        .insert_resource(PauseUiState::default())
        .add_systems(Startup, (setup_world_scene, setup_audio_bank, setup_hud))
        .add_systems(OnEnter(GameMode::Playing), despawn_modals)
        .add_systems(
            Update,
            (
                update_refresh_rate_cap_system,
                sync_cursor_grab_system,
                player_movement_system,
                stream_chunks_system,
                day_night_and_time_system,
                raycast_hover_system,
                gameplay_input_system,
                title_typing_system,
                rebuild_active_modal_system,
                modal_button_system,
                update_hud_system,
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
        compute_bed_wake_time, get_daylight_factor, is_library_dark, next_morning_time,
        SECONDS_PER_DAY, STATIC_SAVE_FILE_BYTES,
    };
    use crate::story::{export_life_story_text, verify_life_story};
    use crate::word_scanner::scan_accidental_words;
    use crate::world::DAILY_EXAMINED_CAP;

    #[test]
    fn library_axis_covers_entire_29_to_1312000_space_with_static_size_and_exact_wrapping() {
        // 2 axes * 49,795 limbs * 64 bits + log2(1,280 books/gallery) > 1,312,000 * log2(29)
        let total_addressable_bits = (AXIS_LIMBS as f64) * 64.0 * 2.0 + (1280.0_f64).log2();
        let required_babel_bits = (CHARS_PER_BOOK as f64) * (29.0_f64).log2();
        assert!(total_addressable_bits > required_babel_bits);

        // Exact carry/borrow wrapping around 0 <-> 2^3,186,880 - 1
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
        assert!(daily.reset_daily_at(&origin_f, &origin_g));
        assert!(!daily.contains_rel(0, (DAILY_EXAMINED_CAP + 39) as i64, Wing::West, 0, 0, 0));
    }

    #[test]
    fn pregenerated_life_story_is_exact_410_by_40_by_80_and_29_char_alphabet() {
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

        assert!(story.pages[0].contains("soren lindholm"));
        let tail = format!("{}{}", story.pages[408], story.pages[409]);
        assert!(tail.contains("soren lindholm"));
        assert!(tail.contains("end of the book of life"));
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
        assert!(reject.match_percent > 3.2 && reject.match_percent < 3.7);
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

        let (wake_dark, woke_morning) = compute_bed_wake_time(late_night);
        assert!(woke_morning);
        assert_eq!(get_daylight_factor(wake_dark), 1.0);
        assert!((0.0..SECONDS_PER_DAY).contains(&wake_dark));

        let (wake_day, woke_morning_day) = compute_bed_wake_time(10.0 * 3600.0);
        assert!(!woke_morning_day);
        assert_eq!(wake_day, 18.0 * 3600.0);

        let after_death = next_morning_time();
        assert_eq!(get_daylight_factor(after_death), 1.0);
        assert!((0.0..SECONDS_PER_DAY).contains(&after_death));
    }

    #[test]
    fn accidental_word_scanner_finds_delimited_words() {
        let sample = format!("{:<3200}", "xqzw light.zzq ,hell, abcd library  zz");
        let hits = scan_accidental_words(&sample);
        assert!(hits.contains(&"light".to_string()));
        assert!(hits.contains(&"hell".to_string()));
        assert!(hits.contains(&"library".to_string()));
    }
}
