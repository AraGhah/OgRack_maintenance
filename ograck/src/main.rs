#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod board;
mod client;
mod game;
mod message;
mod renderer;
mod server;
mod world;
mod settings;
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
use macroquad::input::{
    KeyCode, get_char_pressed, get_last_key_pressed, is_key_down, is_key_pressed,
    is_quit_requested, prevent_quit,
};
use macroquad::main as macroquad_main;
use macroquad::math::Vec2;
use macroquad::miniquad::conf::Icon;
use macroquad::texture::Image;
use macroquad::time::get_time;
use macroquad::window::{Conf, clear_background, next_frame};

fn window_conf() -> Conf {
    Conf {
        window_title: "ograCk!".to_owned(),
        window_width: game::WINDOW_WIDTH as i32,
        window_height: game::WINDOW_HEIGHT as i32,
        window_resizable: false,
        icon: Some(creer_icone()),
        ..Default::default()
    }
}
// AJOUT M3
/// Construit l'icône de la fenêtre à partir de l'image
fn creer_icone() -> Icon {
    let image = Image::from_file_with_format(include_bytes!("../assets/ograck_icon.png"), None)
        .expect("Image d'icône invalide");
    Icon {
        small: redimensionner(&image, 16)
            .try_into()
            .expect("Taille d'icône incorrecte"),
        medium: redimensionner(&image, 32)
            .try_into()
            .expect("Taille d'icône incorrecte"),
        big: redimensionner(&image, 64)
            .try_into()
            .expect("Taille d'icône incorrecte"),
    }
}

// AJOUT M3
/// Redimensionne une image et retourne ses pixels RGBA
fn redimensionner(image: &Image, taille: usize) -> Vec<u8> {
    let largeur = image.width as usize;
    let hauteur = image.height as usize;
    let mut pixels = Vec::with_capacity(taille * taille * 4);
    for y in 0..taille {
        for x in 0..taille {
            let source_x = x * largeur / taille;
            let source_y = y * hauteur / taille;
            let index = (source_y * largeur + source_x) * 4;
            pixels.extend_from_slice(&image.bytes[index..index + 4]);
        }
    }
    pixels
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
            log::debug!(target: "m11", "[SON] musique d'intro lancée, volume = {}", game.settings.music_volume);

            play_sound(
                intro_music,
                PlaySoundParams {
                    looped: true,
                    volume: game.settings.music_volume,
                },
            );
        }

        None => {}
    }
    //memoriser l etat de mouvment
    let mut walking_state = WalkingState::None;
    let mut zombie_sound_playing = false;

    // permet de memoriser le maintien de la touche retour d'une image a l'autre (pour la tache C5)
    let mut backspace_state = BackspaceHoldState::default();
    // etat de la manette conserve d'une image à l'autre
    let mut gilrs_state = GamepadState::new();

    let mut game_music_playing = false;
    let mut end_scene_started = false;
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
        let mut input = lire_entrees(&mut gilrs_state, &mut backspace_state);
        
        // A3 : ESCAPE ouvre un popup de confirmation au lieu de quitter directement
        if game.quit_popup {
            if input.enter {
                break; // ENTER --> le joueur confirme --> on quitte
            }
            if input.escape {
                game.quit_popup = false; // ESCAPE --> le joueur annule
            }
            input = Input::default(); // le jeu ne reçoit pas les touches pendant le popup
        } else if input.escape {
            game.quit_popup = true;
            input = Input::default();
        }

        //memoriser la position avant son changement
        let previous_state = game.get_state();
        let previous_position = game.position;

        game.update(&input);

        // M11 : appliquer tout de suite le volume de la musique choisi par l'hôte
        if let Some(intro_music) = &assets.intro_music {
            set_sound_volume(intro_music, game.settings.music_volume);
        }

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
                GameState::Customize => {
                    // A11 
                }

                GameState::Lobby => {
                    assets.load_lobby().await;
                    assets.uncharge_host_join().await;
                }

                GameState::Playing => {
                    log::debug!(target: "m11", "[PARTIE] fiche utilisée : {:?}", game.settings);
                    assets.uncharge_intro_music().await;
                }

                GameState::Disconnected => {
                    assets.uncharge_intro().await;
                    assets.uncharge_host_join().await;
                    assets.uncharge_lobby().await;
                    assets.uncharge_intro_music().await;
                    assets.uncharge_playing().await;
                    assets.load_disconnected().await;
                    walking_state = WalkingState::None;
                    zombie_sound_playing = false;
                    assets.uncharge_end_scene();
                    end_scene_started = false;
                }
            }
        }

        // Preparer les ressources de la partie progressivement.
        if current_state == GameState::Lobby || current_state == GameState::Playing {
            if !assets.playing_assets_loaded().await {
                assets.load_playing_next().await;
            }
        }
        if game.get_state() == game::GameState::Playing && !game_music_playing {
            if let Some(music) = &assets.game_music {
                log::debug!(target: "m11", "[SON] musique de partie lancée, volume = {}", game.settings.music_volume);
                play_sound(
                    music,
                    PlaySoundParams {
                        looped: true,
                        volume: game.settings.music_volume,
                    },
                );
                game_music_playing = true;
            }
        } else if game.get_state() != game::GameState::Playing {
            game_music_playing = false;
        }

        if current_state == GameState::Playing && game.etat_manche == 2 && !end_scene_started {
            if let Some(music) = &assets.game_music {
                stop_sound(music);
            }

            if let Some(sound) = &assets.human_footsteps_sound {
                stop_sound(sound);
            }

            if let Some(sound) = &assets.zombie_groaning_sound {
                stop_sound(sound);
            }

            walking_state = WalkingState::None;
            zombie_sound_playing = false;

            assets.load_end_scene(game.partie_gagnee).await;

            if let Some(music) = &assets.end_music {
                play_sound(
                    music,
                    PlaySoundParams {
                        looped: true,
                        volume: game.settings.music_volume,
                    },
                );
            }

            end_scene_started = true;
        }

        let in_movement = current_state == Playing && game.position != previous_position;

        // Gerer le grognement lorsque le son est charge.
        match &assets.zombie_groaning_sound {
            Some(zombie_sound) => {
                let volume = zombie_volume(&game)* game.settings.effects_volume; // M11

                if current_state == Playing && game.etat_manche == 0 && volume > 0.0 {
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

        if current_state == Playing && assets.playing_assets_loaded().await {
            moving_sound_effects(&game, &assets, in_movement, &mut walking_state);
        }
        if current_state == GameState::Playing {
            jouer_bips_radar(&mut game, &assets);
        }
        renderer::draw(&game, &assets);

        next_frame().await;
    }
    //arrter les reference de serveur
    drop(game.world.take());
    //demander au worker d annoncer la fermeture du serveur
    drop(game.server.take());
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

// sous ce seuil, la croix est vers la gauche ou vers le haut
const DPAD_LOW_THRESHOLD: f32 = 0.25;

// en haut de ce seuil, la croix est vers la droite ou vers le bas
const DPAD_HIGH_THRESHOLD: f32 = 0.75;

// valeur de la croix au repos
const DPAD_REST: f32 = 0.44;

// etat de la manette conserve d'une image à l'autre
struct GamepadState {
    // None si gilrs n'a pas pu demarrer, donc le jeu reste au clavier
    gilrs: Option<Gilrs>,
    // Manette utilisee en dernier, None si aucune ou si elle est debranchee
    active: Option<GamepadId>,
    // Devient vrai pour toujours des que la manette est utilisée (bon pour A5 et le nom au hasard)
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
fn lire_entrees(gilrs_state: &mut GamepadState, backspace_state: &mut BackspaceHoldState) -> Input {
    let keyboard = lire_clavier();
    let gamepad = lire_manette(gilrs_state);
    let mut input = combine_inputs(keyboard, gamepad);

    // C5 et A4 : la touche retour ou le bouton B maintenu efface en rafale
    let retour_maintenu = is_key_down(KeyCode::Backspace) || bouton_b_maintenu(gilrs_state);
    input.backspace_repeat = should_erase_now(
        retour_maintenu,
        get_time(),
        &mut backspace_state.press_start,
        &mut backspace_state.last_repeat,
    );
    input
}

//lit les entrees du clavier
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
        backspace_repeat: false, //calcule dans la fonction lire_entrees
        tab: is_key_pressed(KeyCode::Tab),
        character: get_char_pressed(),

        escape: is_key_pressed(KeyCode::Escape),
        gamepad_used: false,
        random_name: false,
        sprint: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift), // E6
        stun: is_key_pressed(KeyCode::F),
    }
}

// Lit les entrees de la manette
fn lire_manette(state: &mut GamepadState) -> Input {
    let mut input = Input::default();
    let Some(gilrs) = state.gilrs.as_mut() else {
        return input;
    };

    // La file doit etre videe a chaque image pour que l'etat de la manette soit a jour
    while let Some(Event { id, event, .. }) = gilrs.next_event() {
        match event {
            EventType::ButtonPressed(button, _) => {
                state.active = Some(id);
                state.used = true;
                match button {
                    Button::East => {
                        input.enter = true;
                        input.ready = true;
                    }
                    Button::South => input.backspace = true,
                    Button::North => input.tab = true,
                    Button::West => input.random_name = true,
                    Button::Start => input.start = true,
                    Button::LeftTrigger => input.stun = true,
                    _ => {}
                }
            }
            EventType::ButtonChanged(..) => state.active = Some(id),
            EventType::Disconnected if state.active == Some(id) => state.active = None,
            _ => {}
        }
    }

    if let Some(id) = state.active {
        // gilrs range sous DPadRight (horizontal) et DPadUp (vertical), avec une valeur de 0 a 1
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
        input.sprint = gamepad.is_pressed(Button::RightTrigger); // E6 : bouton R1
    }

    input.gamepad_used = state.used;
    input
}

// Convertit les deux valeurs de la croix en directions, soit up, down, left, right
fn dpad_axes_to_directions(x: f32, y: f32) -> (bool, bool, bool, bool) {
    (
        y < DPAD_LOW_THRESHOLD,
        y > DPAD_HIGH_THRESHOLD,
        x < DPAD_LOW_THRESHOLD,
        x > DPAD_HIGH_THRESHOLD,
    )
}

// Vrai si le bouton B de la manette active est enfonce (pour les taches C5 et A4)
fn bouton_b_maintenu(state: &GamepadState) -> bool {
    match (state.gilrs.as_ref(), state.active) {
        (Some(gilrs), Some(id)) => gilrs.gamepad(id).is_pressed(Button::South),
        _ => false,
    }
}

// Combine le clavier et la manette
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
        backspace_repeat: false, // calcule dans la fonction lire_entrees
        tab: keyboard.tab || gamepad.tab,
        character: keyboard.character,
        escape: keyboard.escape,
        gamepad_used: gamepad.gamepad_used,
        random_name: keyboard.random_name || gamepad.random_name,
        sprint: keyboard.sprint || gamepad.sprint,
        stun: keyboard.stun || gamepad.stun,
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

    if new_state == *walking_state {
        return;
    }

    let walking_sound = |state| match state {
        WalkingState::Human => assets.human_footsteps_sound.as_ref(),
        WalkingState::Zombie => assets.zombie_walking_sound.as_ref(),
        WalkingState::None => None,
    };

    if let Some(sound) = walking_sound(*walking_state) {
        stop_sound(sound);
    }

    if let Some(sound) = walking_sound(new_state) {
        play_sound(
            sound,
            PlaySoundParams {
                looped: true,
                volume: game.settings.effects_volume,
            },
        );
    }

    *walking_state = new_state;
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
    let Some(board) = &game.board else {
        return 0.0;
    };

    let human_pos = Vec2::new(game.position[0], game.position[1]);
    find_zombies(game)
        .into_iter()
        .filter(|&pos| !verify_obstacle(board, human_pos, pos))
        .map(|pos| calculate_distance(human_pos, pos))
        .fold(0.0_f32, |maximum, volume| f32::max(maximum, volume))
}

//verifier si la ligne entre le joueur et le zombie touche un obstacle
fn verify_obstacle(board: &Board, human_pos: Vec2, zombie_pos: Vec2) -> bool {
    let direction = zombie_pos - human_pos;
    let distance = direction.length();

    let stpes = (distance * 10.0).ceil() as usize;
    for steps in 0..=stpes {
        let fraction = steps as f32 / stpes.max(1) as f32;
        let position = human_pos + direction * fraction;

        let x = position.x.round() as usize;
        let y = position.y.round() as usize;
        if board.is_obstacle(x, y) == Some(true) {
            return true;
        }
    }
    false
}

fn jouer_bips_radar(game: &mut Game, assets: &Assets) {
    let Some(debut) = game.radar_debut else {
        return;
    };

    if game.is_zombie || game.etat_manche != 0 {
        return;
    }

    let Some(son) = &assets.radar_beep else {
        return;
    };

    let temps_ecoule = debut.elapsed().as_secs_f64();
    let largeur_plateau = game::WINDOW_WIDTH as f64;
    let taille = game::TILE_SIZE as f64;

    for zombie in &mut game.radar_zombies {
        let x = zombie.0.0;
        let bip_joue = zombie.1;

        let centre_x = (x as f64 + 0.5) * taille;
        let moment_detection = (centre_x / largeur_plateau) * game::DUREE_BALAYAGE_RADAR;

        if !bip_joue && temps_ecoule >= moment_detection {
            play_sound(
                son,
                PlaySoundParams {
                    looped: false,
                    volume: game.settings.effects_volume,
                },
            );
            zombie.1 = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    //1er test si l'humain se deplace tache A12
    #[test]
    fn a12_test_moving_player() {
        let humain = determine_walking_state(Playing, true, false);
        let zombie = determine_walking_state(Playing, true, true);
        let immobile = determine_walking_state(Playing, false, false);

        assert_eq!(humain, WalkingState::Human);
        assert_eq!(zombie, WalkingState::Zombie);
        assert_eq!(immobile, WalkingState::None);
    }

    //2eme test unitaire si le volume diminue avec la distance tache A7
    #[test]
    fn a7_test_volume_decreases_with_distance() {
        let volume_proche = volume_according_to_distance(2.0);
        let volume_loin = volume_according_to_distance(10.0);

        assert!(volume_proche > volume_loin);
        assert_eq!(volume_proche, 0.5);
        assert_eq!(volume_loin, 0.1);
    }
    //3eme test unitaire pour les position M6
    #[test]
    fn m6_test_initial_position() {
        let mut board = Board::new();
        board.tuiles.fill(5);

        let first = board.initial_position(&[]).unwrap();
        let second = board.initial_position(&[first]).unwrap();

        assert_eq!(first, (7, 5));
        assert_eq!(second, (61, 40));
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

    // conversion des valeurs de la croix en directions
    #[test]
    fn a4_croix_au_repos() {
        let directions = dpad_axes_to_directions(0.44, 0.44);
        assert_eq!(directions, (false, false, false, false));
    }
}
