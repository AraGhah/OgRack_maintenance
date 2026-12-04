#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod board;
mod client;
mod game;
mod message;
mod renderer;
mod server;
mod world;

use macroquad::audio::{PlaySoundParams, play_sound, stop_sound};
use macroquad::color::BLACK;
use macroquad::input::{KeyCode, get_char_pressed, is_key_down, is_key_pressed};
use macroquad::main as macroquad_main;
use macroquad::time::get_time;
use macroquad::window::{Conf, clear_background, next_frame};

use assets::Assets;
use game::Game;
use game::Input;

use crate::game::GameState::Playing;
use crate::game::WalkingState;

fn window_conf() -> Conf {
    Conf {
        window_title: "ograCk!".to_owned(),
        window_width: game::WINDOW_WIDTH as i32,
        window_height: game::WINDOW_HEIGHT as i32,
        window_resizable: false,
        ..Default::default()
    }
}

#[macroquad_main(window_conf)]
async fn main() {
    let assets = Assets::load().await;
    let mut game = Game::new();
    play_sound(
        &assets.intro_music,
        PlaySoundParams {
            looped: true,
            volume: 1.0,
        },
    );
    let mut intro_music_playing = true;
    //memoriser l etat de mouvment
    let mut walking_state = WalkingState::None;

    // permet de memoriser le maintien de la touche retour d'une image a l'autre (pour la tache C5)
    let mut backspace_state = BackspaceHoldState::default();

    loop {
        clear_background(BLACK);

        let input = lire_entrees(&mut backspace_state);
        if input.escape {
            break;
        }

        //memoriser la position avant son changement
        let previous_position = game.position;
        game.update(&input);
        let in_movement = game.get_state() == Playing && game.position != previous_position;

        //appel de la methode
        moving_sound_effects(&game, &assets, in_movement, &mut walking_state);

        if intro_music_playing && game.get_state() == game::GameState::Playing {
            stop_sound(&assets.intro_music);
            intro_music_playing = false;

            play_sound(
                &assets.game_music,
                PlaySoundParams {
                    looped: true,
                    volume: 1.0,
                },
            );
        }

        renderer::draw(&game, &assets);

        next_frame().await;
    }
}

// Delai avant que la touche retour maintenu se mette à repeter (pour tache C5)
const BACKSPACE_REPEAT_DELAY: f64 = 0.5;

/// Intervalle entre deux effacements pendant la rafale (pour la tache C5)
const BACKSPACE_REPEAT_INTERVAL: f64 = 0.04;

/// Memoire du maintien de la touche retour, conservee d'une image à l'autre (pour tache C5)
#[derive(Default)]
struct BackspaceHoldState {
    /// Moment de l'appui initial
    press_start: Option<f64>,
    /// Moment du dernier effacement
    last_repeat: Option<f64>,
}

/// Associe les entrées réelles à un nouvel état des entrées
fn lire_entrees(backspace_state: &mut BackspaceHoldState) -> Input {
    Input {
        start: is_key_pressed(KeyCode::Space),
        enter: is_key_pressed(KeyCode::Enter),

        left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
        right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
        up: is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
        down: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
        ready: is_key_pressed(KeyCode::Enter),

        backspace: is_key_pressed(KeyCode::Backspace),
        backspace_repeat: should_erase_now(
            is_key_down(KeyCode::Backspace),
            get_time(),
            &mut backspace_state.press_start,
            &mut backspace_state.last_repeat,
        ),
        tab: is_key_pressed(KeyCode::Tab),
        character: get_char_pressed(),

        escape: is_key_pressed(KeyCode::Escape),
    }
}

// fonction qui decide si la touche retour maintenu doit effacer un caractere a cette image.
// efface tout de suite a l'appui, attend BACKSPACE_REPEAT_DELAY, puis efface a chaque intervalle.Et au relachement, la memoire est remise a 0.
fn should_erase_now(
    is_down: bool,
    now: f64,
    press_start: &mut Option<f64>,
    last_repeat: &mut Option<f64>,
) -> bool {
    if !is_down {
        *press_start = None;
        *last_repeat = None;
        return false;
    }

    let Some(start) = *press_start else {
        *press_start = Some(now);
        return true;
    };

    let next_erase = match *last_repeat {
        None => start + BACKSPACE_REPEAT_DELAY,
        Some(last) => last + BACKSPACE_REPEAT_INTERVAL,
    };

    if now >= next_erase {
        *last_repeat = Some(next_erase);
        true
    } else {
        false
    }
}

///determiner letat de mouvement du joueur
fn determine_walking_state(
    game_state: game::GameState,
    in_movement: bool,
    is_zombie: bool,
) -> WalkingState {
    if !in_movement {
        WalkingState::None
    } else if is_zombie {
        WalkingState::Zombie
    } else {
        WalkingState::Human
    }
}

///commencer les sound effects selon son etat
fn moving_sound_effects(
    game: &Game,
    assets: &Assets,
    in_movement: bool,
    walking_state: &mut WalkingState,
) {
    let new_state = determine_walking_state(game.get_state(), in_movement, game.is_zombie);
    //changer le son seulement quand letat change
    if new_state != *walking_state {
        //Arreter le son
        match *walking_state {
            WalkingState::Human => stop_sound(&assets.human_footsteps_sound),
            WalkingState::Zombie => stop_sound(&assets.zombie_groaning_sound),
            WalkingState::None => {}
        }

        //Jouer le son des pas
        match new_state {
            WalkingState::Human => play_sound(
                &assets.human_footsteps_sound,
                PlaySoundParams {
                    looped: true,
                    volume: 1.0,
                },
            ),
            WalkingState::Zombie => play_sound(
                &assets.zombie_groaning_sound,
                PlaySoundParams {
                    looped: true,
                    volume: 1.0,
                },
            ),
            WalkingState::None => {}
        }
        *walking_state = new_state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    //human
    #[test]
    fn test_moving_human() {
        let resultat = determine_walking_state(Playing, true, false);
        assert_eq!(resultat, WalkingState::Human);
    }
    //zombie
    #[test]
    fn test_moving_zombie() {
        let resultat = determine_walking_state(Playing, true, true);
        assert_eq!(resultat, WalkingState::Zombie);
    }

    //joueur immobile
    #[test]
    fn test_no_movement() {
        let resultat = determine_walking_state(Playing, false, false);
        assert_eq!(resultat, WalkingState::None);
    }

    // simule une image, donc appelle should_erase_now avec la memoire donnee
    fn simuler_image(state: &mut BackspaceHoldState, is_down: bool, now: f64) -> bool {
        should_erase_now(is_down, now, &mut state.press_start, &mut state.last_repeat)
    }
    #[test]
    fn c5_appui_pause_puis_rafale() {
        let mut state = BackspaceHoldState::default();
        assert!(simuler_image(&mut state, true, 0.0)); // efface
        assert!(!simuler_image(&mut state, true, 0.3)); // pause, donc rien
        assert!(simuler_image(&mut state, true, 0.5)); // efface
        assert!(!simuler_image(&mut state, true, 0.52)); // si trop tot, rien
        assert!(simuler_image(&mut state, true, 0.54)); // un intervalle, donc efface
    }

    #[test]
    fn c5_relachement_remet_la_pause_a_zero() {
        let mut state = BackspaceHoldState::default();
        simuler_image(&mut state, true, 0.0);
        simuler_image(&mut state, false, 1.0); // relachement
        assert!(simuler_image(&mut state, true, 10.0)); // appui, donc efface
        assert!(!simuler_image(&mut state, true, 10.3)); // la pause recommence
    }
}
