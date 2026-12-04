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
use macroquad::time::get_time;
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
    let direction = zombie_pos - human_pos;
    let distance = direction.length();

    let stpes = (distance * 10.0).ceil() as usize;
    for steps in 0..=stpes {
        let fraction = steps as f32 / stpes.max(1) as f32;
        let fraction = steps as f32 / steps.max(1) as f32;
        let position = human_pos + direction * fraction;

        let x = position.x.round() as usize;
        let y = position.y.round() as usize;
        if board.is_obstacle(x, y) == Some(true) {
            return true;
        }
    }
    false
}
#[cfg(test)]
mod tests {
    use super::*;
    //1er test si l'humain se deplace tache A12
    #[test]
    fn test_moving_human() {
        let resultat = determine_walking_state(Playing, true, false);
        assert_eq!(resultat, WalkingState::Human);
    }

    //2eme test unitaire si le volume diminue avec la distance tache A7
    #[test]
    fn test_volume_decreases_with_distance() {
        let volume_proche = volume_according_to_distance(2.0);
        let volume_loin = volume_according_to_distance(10.0);

        assert!(volume_proche > volume_loin);
        assert_eq!(volume_proche, 0.5);
        assert_eq!(volume_loin, 0.1);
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
