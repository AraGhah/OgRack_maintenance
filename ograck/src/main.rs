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
use macroquad::input::{
    KeyCode, get_char_pressed, get_last_key_pressed, is_key_down, is_key_pressed,
    is_quit_requested, prevent_quit,
};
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
    prevent_quit();
    let mut assets = Assets::load().await;

    //Initialiser le logger pour afficher les messages de debug
    env_logger::init();
    let mut game = Game::new();
    match &assets.intro_music {
        Some(intro_music) => {
            play_sound(
                intro_music,
                PlaySoundParams {
                    looped: true,
                    volume: 1.0,
                },
            );
        }

        None => {}
    }
    //memoriser l etat de mouvment
    let mut walking_state = WalkingState::None;
    let mut zombie_sound_playing = false;

    loop {
        clear_background(BLACK);

        if is_quit_requested() {
            break;
        }

        if game.get_state() == GameState::Disconnected {
            if get_last_key_pressed().is_some() {
                break;
            }

            renderer::draw(&game, &assets);
            next_frame().await;
            continue;
        }
        let input = lire_entrees();
        if input.escape {
            break;
        }

        //memoriser la position avant son changement
        let previous_state = game.get_state();
        let previous_position = game.position;

        game.update(&input);

        let current_state = game.get_state();

        // Gérer les ressources lorsqu'on change d'écran.
        if previous_state != current_state {
            match current_state {
                GameState::Intro => {}

                GameState::HostJoin => {
                    assets.load_host_join().await;

                    assets.uncharge_intro().await;
                    assets.uncharge_lobby().await;
                    assets.uncharge_playing().await;

                    walking_state = WalkingState::None;
                    zombie_sound_playing = false;
                }

                GameState::Lobby => {
                    assets.load_lobby().await;
                    assets.uncharge_host_join().await;
                }

                GameState::Playing => {
                    assets.uncharge_lobby().await;
                    assets.uncharge_intro_music().await;
                }

                GameState::Disconnected => {
                    assets.uncharge_intro().await;
                    assets.uncharge_host_join().await;
                    assets.uncharge_lobby().await;
                    assets.uncharge_intro_music().await;
                    assets.uncharge_playing().await;

                    walking_state = WalkingState::None;
                    zombie_sound_playing = false;
                }
            }
        }

        // Preparer les ressources de la partie progressivement.
        if current_state == GameState::Lobby || current_state == GameState::Playing {
            if !assets.playing_assets_loaded().await {
                assets.charge_next_playing().await;
            }
        }

        let in_movement = current_state == Playing && game.position != previous_position;

        // Gerer le grognement lorsque le son est charge.
        match &assets.zombie_groaning_sound {
            Some(zombie_sound) => {
                let volume = zombie_volume(&game);

                if current_state == Playing && volume > 0.0 {
                    if !zombie_sound_playing {
                        play_sound(
                            zombie_sound,
                            PlaySoundParams {
                                looped: true,
                                volume,
                            },
                        );

                        zombie_sound_playing = true;
                    } else {
                        set_sound_volume(zombie_sound, volume);
                    }
                } else if zombie_sound_playing {
                    stop_sound(zombie_sound);
                    zombie_sound_playing = false;
                }
            }

            None => {}
        }

        // Gérer les pas quand les ressources de la partie sont chargées.
        if current_state == Playing && assets.playing_assets_loaded().await {
            moving_sound_effects(&game, &assets, in_movement, &mut walking_state);
        }
        renderer::draw(&game, &assets);

        next_frame().await;
    }
    //arrter les reference de serveur
    drop(game.world.take());
    //demander au worker d annoncer la fermeture du serveur
    drop(game.server.take());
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

    if new_state != *walking_state {
        match &assets.human_footsteps_sound {
            Some(sound) => {
                if *walking_state == WalkingState::Human || *walking_state == WalkingState::Zombie{
                    stop_sound(sound);
                }

                if new_state == WalkingState::Human || new_state == WalkingState::Zombie{
                    play_sound(
                        sound,
                        PlaySoundParams {
                            looped: true,
                            volume: 1.0,
                        },
                    );
                }
            }

            None => {}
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
        let _fraction = steps as f32 / stpes.max(1) as f32;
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

    //3eme test unitaire pour les position M6
    #[test]
    fn test_initial_position() {
        let board = Board::new();
        let first = board.initial_position(&[]).unwrap();
        let second = board.initial_position(&[first]).unwrap();

        assert_eq!(first, (0, 5));
        assert_eq!(second, (50, 40));
    }
}
