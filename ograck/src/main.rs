#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod board;
mod client;
mod game;
mod message;
mod renderer;
mod server;
mod world;

use crate::board::Board;
use crate::game::GameState;
use crate::game::GameState::Playing;
use crate::game::WalkingState::{self};
use assets::Assets;
use game::Game;
use game::Input;
use macroquad::audio::{PlaySoundParams, play_sound, set_sound_volume, stop_sound};
use macroquad::color::BLACK;
use macroquad::input::{KeyCode, get_char_pressed, is_key_down, is_key_pressed};
use macroquad::main as macroquad_main;
use macroquad::math::Vec2;
use macroquad::window::{Conf, clear_background, next_frame};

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

    //Initialiser le logger pour afficher les messages de debug
    env_logger::init();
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
    let mut zombie_sound_playing = false;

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

        //calculer le volume
        let volume = zombie_volume(&game);


        if volume > 0.0 {
            if !zombie_sound_playing {
                play_sound(
                    &assets.zombie_groaning_sound,
                    PlaySoundParams {
                        looped: true,
                        volume,
                    },
                );

                zombie_sound_playing = true;
            } else {
                set_sound_volume(&assets.zombie_groaning_sound, volume);
            }
        } else if zombie_sound_playing {
            stop_sound(&assets.zombie_groaning_sound);
            zombie_sound_playing = false;
        }


        //appel de la methode
        moving_sound_effects(&game, &assets, in_movement, &mut walking_state);

        if intro_music_playing && game.get_state() == game::GameState::Playing {
            stop_sound(&assets.intro_music);
            intro_music_playing = false;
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
    _game_state: GameState,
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
            WalkingState::Zombie => {}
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
            WalkingState::Zombie => {}
            WalkingState::None => {}
        }
        *walking_state = new_state;
    }
}

//calculer le volume du son selon la distance entre le joueur et le zombie
fn volume_according_to_distance(distance: f32) -> f32 {
    if distance > 15.0 {
        0.0
    } else {
        1.0 / distance.max(1.0)
    }
}

//calculer la distance entre le joueur et le zombie pour ajuster le volume du son
fn calculate_distance(human_pos: Vec2, zombie_pos: Vec2) -> f32 {
    let difference_x = human_pos.x - zombie_pos.x;
    let difference_y = human_pos.y - zombie_pos.y;

    let distance = (difference_x.powi(2) + difference_y.powi(2)).sqrt();
    volume_according_to_distance(distance)
}

//trouver les zombies dans le jeu et retourner leurs positions en tant que vecteurs 2D
fn find_zombies(game: &Game) -> Vec<Vec2> {
    game.other_players
        .iter()
        .filter(|player| {
            game.other_player_zombie_states
                .get(player.0)
                .map(|etat| *etat)
                .unwrap_or(false)
        })
        .map(|(_id, position)| Vec2::new(position.0 as f32, position.1 as f32))
        .collect()
}
//conertir sa position en vecteur 2D et calculer le volume du son pour chaque zombie
fn zombie_volume(game: &Game) -> f32 {
    let human_pos = Vec2::new(game.position[0], game.position[1]);
    let mut volume_max = 0.0_f32;

    if let Some(board) = &game.board {
        for zombie_pos in find_zombies(game) {
            let volume = if verify_obstacle(board, human_pos, zombie_pos) {
                0.0
            } else {
                calculate_distance(human_pos, zombie_pos)
            };

            volume_max = volume_max.max(volume);
        }
    }

    volume_max
}
//verifier si la ligne entre le joueur et le zombie touche un obstacle
fn verify_obstacle(board: &Board, human_pos: Vec2, zombie_pos: Vec2) -> bool {
    let min_x = human_pos.x.min(zombie_pos.x).floor().max(0.0) as usize;
    let max_x = human_pos.x.max(zombie_pos.x).ceil() as usize;

    let min_y = human_pos.y.min(zombie_pos.y).floor().max(0.0) as usize;
    let max_y = human_pos.y.max(zombie_pos.y).ceil() as usize;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            if board.is_obstacle(x, y) == Some(true) {
                if line_touches_tile(human_pos, zombie_pos, x, y) {
                    return true;
                }
            }
        }
    }
    false
}

// Determiner
fn line_touches_tile(start: Vec2, end: Vec2, tile_x: usize, tile_y: usize) -> bool {
    let mut entry = 0.0_f32;
    let mut exit = 1.0_f32;

    let centers = [tile_x as f32, tile_y as f32];
    let starts = [start.x, start.y];
    let ends = [end.x, end.y];

    for axis in 0..2 {
        let min = centers[axis] - 0.5;
        let max = centers[axis] + 0.5;
        let direction = ends[axis] - starts[axis];

        if direction == 0.0 {
            if starts[axis] < min || starts[axis] > max {
                return false;
            }
        } else {
            let t1 = (min - starts[axis]) / direction;
            let t2 = (max - starts[axis]) / direction;

            entry = entry.max(t1.min(t2));
            exit = exit.min(t1.max(t2));

            if entry > exit {
                return false;
            }
        }
    }

    true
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
