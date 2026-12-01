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

    loop {
        clear_background(BLACK);

        let input = lire_entrees();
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

/// Associe les entrées réelles à un nouvel état des entrées
fn lire_entrees() -> Input {
    Input {
        start: is_key_pressed(KeyCode::Space),
        enter: is_key_pressed(KeyCode::Enter),

        left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
        right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
        up: is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
        down: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
        ready: is_key_pressed(KeyCode::Enter),

        backspace: is_key_pressed(KeyCode::Backspace),
        tab: is_key_pressed(KeyCode::Tab),
        character: get_char_pressed(),

        escape: is_key_pressed(KeyCode::Escape),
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
}
