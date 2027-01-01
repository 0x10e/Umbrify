//! All tests of the lab in one program. Each file as a program of its own would contain the whole interface once more, and
//! linking them took longer than running them. One file: `cargo test -p umbrify-lab --test all panels::`.

mod ask_again;
mod audiobook;
mod autoscroll;
mod built_ins;
mod cards;
mod concerts;
mod discover;
mod episode;
mod extensions;
mod feeds;
mod feel;
mod first_user;
mod flight;
mod free_account;
mod grave;
mod interaction_table;
mod interaction_walks;
mod jam;
mod key_tempo;
mod languages;
mod library;
mod light_themes;
mod line_and_light;
mod local_songs;
mod local_sound;
mod long_selection;
mod looks;
mod loose_ends;
mod menus_dialogs;
mod miniplayer;
mod missing_requests_a;
mod music;
mod music_look;
mod music_walks;
mod our_lyrics;
mod own_times;
mod panel_parity;
mod panel_walks;
mod panels;
mod people_layout;
mod people_walks;
mod player_room;
mod playlist_mixing;
mod plays_ui;
mod pointer;
mod profile;
mod quiet;
mod save_sheet;
mod saved_start;
mod scroll;
mod settings;
mod setup;
mod shared_controls;
mod shell;
mod shell_parity;
mod show;
mod sign_in;
mod sorted_stays;
mod themes;
mod touch;
mod translation;
mod updates;
mod whole_look;
mod widgets;
mod window;
mod windows;

/// These need a program of their own: one counts what is allocated, the other measures.
const APART: [&str; 2] = ["light_rows", "pictures_bench"];

/// Cargo does not look for them any more, so a new file that is not named above would never run.
#[test]
fn no_file_with_tests_is_forgotten() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let named = include_str!("all.rs");
    for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
        let name = file.file_stem().unwrap().to_str().unwrap();
        if file.extension().is_some_and(|e| e == "rs") && name != "all" && !APART.contains(&name) {
            assert!(named.contains(&format!("\nmod {name};\n")), "tests/all.rs does not name {name}");
        }
    }
}
