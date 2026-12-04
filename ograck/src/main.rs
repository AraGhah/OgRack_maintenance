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
use gilrs::{Button, Event, EventType, GamepadId, Gilrs};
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
    // etat de la manette conservee d'un etat a l'autre (A4)
    let mut gilrs_state = GamepadState::new();

    loop {
        clear_background(BLACK);

        let input = lire_entrees(&mut gilrs_state);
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

/// Sous ce seuil, la croix est vers la gauche (axe horizontal) ou vers le haut (vertical) (A4)
const DPAD_LOW_THRESHOLD: f32 = 0.25;

/// Au-dessus de ce seuil, la croix est vers la droite ou vers le bas (A4)
const DPAD_HIGH_THRESHOLD: f32 = 0.75;

/// Valeur de la croix au repos, observée avec la manette du cours (A4)
const DPAD_REST: f32 = 0.44;

/// État de la manette conservé d'une image à l'autre (A4)
struct GamepadState {
    /// None si gilrs n'a pas pu démarrer : le jeu reste au clavier
    gilrs: Option<Gilrs>,
    /// Manette utilisée en dernier, None si aucune ou si elle est débranchée
    active: Option<GamepadId>,
    /// Devient vrai pour toujours dès que la manette est utilisée (signal pour A5)
    used: bool,
}

impl GamepadState {
    fn new() -> Self {
        Self {
            gilrs: Gilrs::new().ok(),
            active: None,
            used: false,
        }
    }
}

/// Associe les entrées réelles à un nouvel état des entrées
///
/// Combine le clavier et la manette (A4).
fn lire_entrees(gilrs_state: &mut GamepadState) -> Input {
    let keyboard = lire_clavier();
    let gamepad = lire_manette(gilrs_state);
    combine_inputs(keyboard, gamepad)
}

/// Lit les entrées du clavier
fn lire_clavier() -> Input {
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
        gamepad_used: false,
        random_name: false,
    }
}

/// Lit les entrées de la manette (A4)
///
/// Les boutons sont des fronts, lus dans les événements. Les directions sont des
/// niveaux, lus dans l'état de la manette active. Échap et le texte restent au clavier.
fn lire_manette(state: &mut GamepadState) -> Input {
    let mut input = Input::default();
    let Some(gilrs) = state.gilrs.as_mut() else {
        return input;
    };

    // La file doit être vidée à chaque image pour que l'état de la manette soit à jour
    while let Some(Event { id, event, .. }) = gilrs.next_event() {
        eprintln!("manette : {:?}", event); // ← AJOUT TEMPORAIRE
        match event {
            EventType::ButtonPressed(button, _) => {
                state.active = Some(id);
                state.used = true;
                match button {
                    // Convention Nintendo : A (à droite) valide, B (en bas) efface
                    Button::East => {
                        input.enter = true;
                        input.ready = true;
                    }
                    Button::South => input.backspace = true,
                    Button::North => input.tab = true,
                    Button::West => input.random_name = true,
                    Button::Start => input.start = true,
                    _ => {}
                }
            }
            // La croix de cette manette arrive comme des valeurs de bouton qui changent
            EventType::ButtonChanged(..) => state.active = Some(id),
            EventType::Disconnected if state.active == Some(id) => state.active = None,
            _ => {}
        }
    }

    if let Some(id) = state.active {
        // Cette manette envoie la croix comme deux axes, que gilrs range sous
        // DPadRight (horizontal) et DPadUp (vertical), avec une valeur de 0 à 1
        let gamepad = gilrs.gamepad(id);
        let horizontal = gamepad
            .button_data(Button::DPadRight)
            .map_or(DPAD_REST, |data| data.value());
        let vertical = gamepad
            .button_data(Button::DPadUp)
            .map_or(DPAD_REST, |data| data.value());

        let (up, down, left, right) = dpad_axes_to_directions(horizontal, vertical);
        if up || down || left || right {
            state.used = true;
        }
        input.up = up;
        input.down = down;
        input.left = left;
        input.right = right;
    }

    input.gamepad_used = state.used;
    input
}

/// Convertit les deux valeurs de la croix en directions (up, down, left, right) (A4)
///
/// Chaque valeur va de 0 à 1 : environ 0,44 au repos, 0 vers la gauche ou le haut,
/// 1 vers la droite ou le bas. Chaque axe est vérifié séparément : deux directions
/// à la fois donnent une diagonale.
fn dpad_axes_to_directions(x: f32, y: f32) -> (bool, bool, bool, bool) {
    (
        y < DPAD_LOW_THRESHOLD,
        y > DPAD_HIGH_THRESHOLD,
        x < DPAD_LOW_THRESHOLD,
        x > DPAD_HIGH_THRESHOLD,
    )
}

/// Combine le clavier et la manette avec un OU logique (A4)
///
/// Le texte tapé et Échap viennent seulement du clavier.
fn combine_inputs(keyboard: Input, gamepad: Input) -> Input {
    Input {
        start: keyboard.start || gamepad.start,
        enter: keyboard.enter || gamepad.enter,
        left: keyboard.left || gamepad.left,
        right: keyboard.right || gamepad.right,
        up: keyboard.up || gamepad.up,
        down: keyboard.down || gamepad.down,
        ready: keyboard.ready || gamepad.ready,
        backspace: keyboard.backspace || gamepad.backspace,
        tab: keyboard.tab || gamepad.tab,
        character: keyboard.character,
        escape: keyboard.escape,
        gamepad_used: gamepad.gamepad_used,
        random_name: keyboard.random_name || gamepad.random_name,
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

    // A4 : conversion des valeurs de la croix en directions
    #[test]
    fn a4_croix_au_repos() {
        let directions = dpad_axes_to_directions(0.44, 0.44);
        assert_eq!(directions, (false, false, false, false));
    }

    #[test]
    fn a4_croix_en_diagonale_bas_droite() {
        let directions = dpad_axes_to_directions(1.0, 1.0);
        assert_eq!(directions, (false, true, false, true));
    }
}
