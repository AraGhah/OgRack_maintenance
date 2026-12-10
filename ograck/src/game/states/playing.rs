use super::super::{Game, GameState, Input};
use crate::board::Board;
use crate::game::{GlitchKind, MovementSpeed, build_leaderboard, tirer_delai_glitch};
use crate::message::Message;
use crate::renderer::calculer_luminosite;
use macroquad::time::{get_frame_time, get_time};

const OBSTACLES_RETRY_SECONDS: f64 = 0.5;
const FRENZY_SECONDS: f64 = 10.0; // E4 : durée de la frénésie
const SPRINT_MULTIPLIER: f32 = 1.5; // E6 
const ENDURANCE_DRAIN: f32 = 25.0; // E6 : perte par seconde en sprintant 
const ENDURANCE_REGEN: f32 = 10.0; // E6 : gain par seconde au repos 
use std::time::Instant;

/// Gère les interactions de la scène d'action
pub fn update(game: &mut Game, input: &Input) {
    if let Some(client) = &game.client {
        // C3 : redemander le plateau tant qu'il n'est pas reçu (paquet UDP perdu)
        let now = get_time();
        if should_request_obstacles(game.board.is_some(), now, game.obstacles_last_requested) {
            let request = Message::C2SObstacles {
                id: game.my_id.clone(),
            };

            match client.send(&request) {
                Ok(()) => {
                    game.obstacles_requested = true;
                    game.obstacles_last_requested = now;
                }
                Err(error) => eprintln!("Échec de récupération des obstacles: {error}"),
            }
        }

        if game.last_sent_zombie_state != Some(game.is_zombie) {
            let message = Message::C2SZombieState {
                id: game.my_id.clone(),
                is_zombie: game.is_zombie,
            };

            match client.send(&message) {
                Ok(()) => game.last_sent_zombie_state = Some(game.is_zombie),
                Err(error) => eprintln!("Échec d'envoi de l'état zombie au serveur: {error}"),
            }
        }

        loop {
            match client.receive() {
                Ok(Some(Message::S2CManche {
                    numero,
                    etat,
                    x,
                    y,
                    gagnant,
                })) => {
                    if numero < game.numero_manche
                        || (numero == game.numero_manche && etat < game.etat_manche)
                    {
                        continue;
                    }
                    if numero > game.numero_manche {
                        game.radar_debut = None;
                        game.radar_zombies.clear();
                        game.numero_manche = numero;
                        game.is_zombie = false;
                        game.movement_speed = MovementSpeed::Fast;
                        game.movement_target = None;
                        game.position = [x as f32, y as f32];
                        game.initial_position_received = true;
                        game.last_sent_position = None;
                        game.last_sent_zombie_state = Some(false);
                        game.batterie = 100.0;
                        game.endurance = 100.0; // E6
                        game.stun_until = 0.0; // E8
                    }
                    game.etat_manche = etat;
                    game.partie_gagnee = gagnant;
                }
                Ok(Some(Message::S2CPosition { id, x, y })) => {
                    if id == game.my_id {
                        if !game.initial_position_received {
                            game.position = [x as f32, y as f32];
                            game.initial_position_received = true;
                        }
                    } else {
                        // M7 : la direction vient du déplacement entre l'ancienne et la nouvelle position
                        if let Some((ancien_x, ancien_y)) = game.other_players.get(&id) {
                            let dx = (x as i32 - *ancien_x as i32).signum();
                            let dy = (y as i32 - *ancien_y as i32).signum();
                            if (dx, dy) != (0, 0) {
                                game.other_player_directions.insert(id.clone(), (dx, dy));
                            }
                            let est_zombie = game.other_player_zombie_states.get(&id) == Some(&true);
                            if est_zombie && (dx, dy) != (0, 0) {
                                game.footprints.push(((*ancien_x, *ancien_y), get_time()));
                            }
                        }
                        game.other_players.insert(id, (x, y));
                    }
                }

                Ok(Some(Message::S2CObstacles { partie, obstacles })) => {
                    if game.board.is_none() && partie < 3 {
                        game.obstacles_parts[partie] = Some(obstacles);

                        if let [Some(a), Some(b), Some(c)] = &game.obstacles_parts {
                            let obstacles = format!("{}{}{}", a, b, c);

                            game.board = Board::from(obstacles);

                            if game.board.is_none() {
                                eprintln!("Le plateau reçu est invalide.");
                                game.obstacles_parts = [None, None, None];
                                game.obstacles_requested = false;
                            }
                        }
                    }
                }
                Ok(Some(Message::S2CZombieState { id, is_zombie })) => {
                    if id != game.my_id {
                        // E4 : un humain vient d'être attrapé, les zombies accélèrent 10 secondes
                        let deja_zombie = game.other_player_zombie_states.get(&id) == Some(&true);
                        if is_zombie && !deja_zombie && game.is_zombie {
                            game.frenzy_until = get_time() + FRENZY_SECONDS;
                        }
                        game.other_player_zombie_states.insert(id, is_zombie);
                    }
                }
                //retire le joueur
                Ok(Some(Message::S2CPlayerLeft { id })) => {
                    game.other_players.remove(&id);
                    game.other_player_zombie_states.remove(&id);
                }

                Ok(Some(Message::S2CRadar {
                    position,
                    version,
                    scan_id,
                    manche,
                    zombies,
                })) => {
                    if version >= game.radar_version {
                        game.radar_position = position;
                        game.radar_version = version;
                    }
                    if scan_id > game.radar_dernier_scan && manche == game.numero_manche {
                        println!(
                            "Radar : {} zombie(s) détecté(s), positions : {:?}",
                            zombies.len(),
                            zombies
                        );
                        game.radar_dernier_scan = scan_id;

                        if !game.is_zombie && game.etat_manche == 0 {
                            game.radar_debut = Some(Instant::now());

                            game.radar_zombies =
                                zombies.iter().map(|&position| (position, false)).collect();
                        }
                    }
                }

                Ok(Some(Message::S2CStun { manche })) => {
                    if game.is_zombie && manche == game.numero_manche {
                        game.stun_until = get_time() + 5.0;
                    }
                }

                Ok(Some(Message::S2CZombify)) => {
                    game.radar_debut = None;
                    game.radar_zombies.clear();
                    game.movement_speed = MovementSpeed::Slow;
                    game.is_zombie = true;
                    game.last_sent_zombie_state = None;
                }

                Ok(Some(Message::NETServerShutdown)) => {
                    game.set_state(GameState::Disconnected);
                    return;
                }
                Ok(Some(Message::S2CScoreboard { round, entries })) => {
                    // les 5 secondes demarrent seulement pour le classement d'une nouvelle manche
                    if game.scoreboard_round != Some(round) {
                        game.scoreboard_round = Some(round);
                        game.scoreboard_received_at = Some(Instant::now());
                    }
                    game.scoreboard = build_leaderboard(entries);
                }
                Ok(Some(Message::S2CPiles {
                    piles,
                    version,
                    recharges,
                })) => {
                    if version >= game.version_piles {
                        game.piles = piles;
                        game.version_piles = version;

                        if recharges > game.nombre_recharges {
                            if !game.is_zombie {
                                game.batterie = 100.0;
                            }

                            game.nombre_recharges = recharges;
                        }
                    }
                } // IA

                Ok(Some(Message::S2CAntidote { position, version })) => {
                    if version >= game.version_antidote {
                        game.antidote = position;
                        game.version_antidote = version;
                    }
                }
                Ok(Some(_)) => {}
                Ok(None) => break,

                Err(error) => {
                    eprintln!("Échec de réception des messages en provenance du serveur : {error}");

                    game.set_state(GameState::Disconnected);
                    return;
                }
            }
        }

        if let Some(board) = &game.board {
            if input.stun
                && game.batterie >= 90.0
                && game.est_lampe_active()
                && game.etat_manche == 0
                && game.initial_position_received
            {
                for (id, &(x, y)) in &game.other_players {
                    if game.other_player_zombie_states.get(id) == Some(&true)
                        && calculer_luminosite(game, board, x, y) > 0.0
                    {
                        let message = Message::C2SStun {
                            id: game.my_id.clone(),
                            cible: id.clone(),
                            manche: game.numero_manche,
                        };

                        match client.send(&message) {
                            Ok(()) => {
                                if let Some(batterie) = batterie_apres_stun(game.batterie) {
                                    game.batterie = batterie;
                                }
                            }
                            Err(error) => {
                                eprintln!("Échec d'envoi du stun : {error}");
                            }
                        }

                        break;
                    }
                }
            }
            if !game.is_zombie {
                game.batterie = drainer_batterie(game.batterie, get_frame_time());
            }
            if game.etat_manche != 0 {
                return;
            }
            if game.board.is_none() || !game.initial_position_received {
                return;
            }
            if game.is_zombie && get_time() < game.stun_until {
                return;
            }
            if game.movement_target.is_none() {
                let direction = (
                    axis_direction(input.right, input.left),
                    axis_direction(input.down, input.up),
                );

                if direction != (0, 0) {
                    game.direction = (direction.0 as i32, direction.1 as i32);
                }

                game.movement_target = adjacent_empty_tile(board, game.position, direction);

                if game.movement_target.is_none() && direction.0 != 0 && direction.1 != 0 {
                    // est ce que le joueur se déplace en diagonale et y a un mur ?
                    game.movement_target =
                        adjacent_empty_tile(board, game.position, (direction.0, 0)); // deplacement horizontal

                    if game.movement_target.is_none() {
                        // y a un mur horizontal ?
                        game.movement_target =
                            adjacent_empty_tile(board, game.position, (0, direction.1)); // deplacement vertical
                    }
                }
            }
            // E6 : l'endurance remonte doucement quand on ne sprinte pas
            if !input.sprint {
                game.endurance = (game.endurance + ENDURANCE_REGEN * get_frame_time()).min(100.0);
            }
            if let Some(target) = game.movement_target {
                let mut vitesse = game.movement_speed.tiles_per_second(&game.settings);
                // E4 : un zombie va 2.5 fois plus vite
                if game.is_zombie && get_time() < game.frenzy_until {
                    vitesse *= 2.5;
                }
                // E6 : un humain qui sprint va plus vite et utilise son endurance
                if input.sprint && !game.is_zombie && game.endurance > 0.0 {
                    vitesse *= SPRINT_MULTIPLIER;
                    game.endurance = (game.endurance - ENDURANCE_DRAIN * get_frame_time()).max(0.0);
                }
                let distance = vitesse * get_frame_time();

                if advance_toward_tile(&mut game.position, target, distance) {
                    game.position = [target.0 as f32, target.1 as f32];
                    game.movement_target = None;
                }
            }

            let position = (
                game.position[0].round() as usize,
                game.position[1].round() as usize,
            );

            if game.last_sent_position != Some(position) {
                let message = Message::C2SPosition {
                    id: game.my_id.clone(),
                    x: position.0,
                    y: position.1,
                };

                match client.send(&message) {
                    Ok(()) => game.last_sent_position = Some(position),
                    Err(error) => eprintln!("Échec d'envoi de la position au serveur: {error}"),
                }
            }
        }
    }

    // E10 : les traces de moins de 5 secondes
    let maintenant = get_time();
    game.footprints.retain(|(_, heure)| maintenant - heure < 5.0);

    // les minuteurs des glitches avancent seulement pour un humain en jeu
    if game.board.is_some() && !game.is_zombie {
        avancer_glitch(game, get_frame_time());
    }
}

fn drainer_batterie(batterie: f32, dt: f32) -> f32 {
    (batterie - dt * (100.0 / 180.0)).clamp(0.0, 100.0)
}

fn batterie_apres_stun(batterie: f32) -> Option<f32> {
    if batterie >= 90.0 {
        Some(batterie - 90.0)
    } else {
        None
    }
}

/// Fait avancer les minuteurs des glitches de la lampe
/// Quand le delai est ecoule, un glitch commence avec un type et une duree au hasard.
/// Quand le glitch se termine, le prochain delai est tire selon la batterie actuelle.
fn avancer_glitch(game: &mut Game, dt: f32) {
    if game.glitch_kind.is_some() {
        game.glitch_remaining -= dt;

        if game.glitch_remaining <= 0.0 {
            game.glitch_kind = None;
            game.glitch_cooldown = tirer_delai_glitch(game.batterie);
        }
    } else if game.batterie > 0.0 {
        game.glitch_cooldown -= dt;

        if game.glitch_cooldown <= 0.0 {
            // pile ou face pour le type, puis une duree dans la plage de D1
            let (kind, duration) = if rand::random_bool(0.5) {
                (GlitchKind::Coupure, rand::random_range(0.15..=0.45))
            } else {
                (GlitchKind::Vacillement, rand::random_range(0.5..=1.2))
            };

            game.glitch_kind = Some(kind);
            game.glitch_duration = duration;
            game.glitch_remaining = duration;
        }
    }
}

/// Renvoie la direction d'un axe sous forme de nombre
fn axis_direction(positive: bool, negative: bool) -> isize {
    match (positive, negative) {
        (true, false) => 1,
        (false, true) => -1,
        _ => 0,
    }
}

/// Cherche la tuile voisine vers laquelle le personnage peut se déplacer.
///
/// Tient compte de la direction du personnage.
/// Renvoie l'emplacement de la tuile voisine (Some) si elle est libre ou None
/// si le déplacement est impossible.
fn adjacent_empty_tile(
    board: &Board,
    position: [f32; 2],
    direction: (isize, isize),
) -> Option<(usize, usize)> {
    if direction == (0, 0) {
        return None;
    }

    let current_x = position[0].round() as usize;
    let current_y = position[1].round() as usize;
    let next_x = current_x.checked_add_signed(direction.0)?;
    let next_y = current_y.checked_add_signed(direction.1)?;

    if board.is_obstacle(next_x, next_y) != Some(false) {
        return None;
    }

    if direction.0 != 0
        && direction.1 != 0
        && (board.is_obstacle(next_x, current_y) != Some(false)
            || board.is_obstacle(current_x, next_y) != Some(false))
    {
        return None;
    }

    Some((next_x, next_y))
}

/// Fait avancer progressivement le joueur vers une tuile cible
///
/// Si le personnage atteint la tuile cible lors du déplacement, la fonction le place
/// sur la tuile et retourne true.
/// Les déplacements sont en nombres décimaux, les positions sont entières.
fn advance_toward_tile(position: &mut [f32; 2], target: (usize, usize), distance: f32) -> bool {
    let delta_x = target.0 as f32 - position[0];
    let delta_y = target.1 as f32 - position[1];
    let remaining = (delta_x * delta_x + delta_y * delta_y).sqrt();

    if remaining <= distance {
        position[0] = target.0 as f32;
        position[1] = target.1 as f32;

        true
    } else {
        position[0] += delta_x / remaining * distance;
        position[1] += delta_y / remaining * distance;

        false
    }
}
/// Détermine s'il faut (re)demander le plateau au serveur
///
/// Tant que le plateau n'est pas reçu, la demande est renvoyée à intervalle régulier
/// au cas où un paquet UDP aurait été perdu.
fn should_request_obstacles(board_received: bool, now: f64, last_requested: f64) -> bool {
    !board_received && now - last_requested >= OBSTACLES_RETRY_SECONDS
}

#[cfg(test)]
mod tests_e7 {
    use super::*;

    #[test]
    fn e7_drainage_batterie() {
        assert!((drainer_batterie(100.0, 90.0) - 50.0).abs() < 0.001); // le abs a été rechercher sur internet
        assert_eq!(drainer_batterie(100.0, 180.0), 0.0);
        assert_eq!(drainer_batterie(0.0, 1.0), 0.0);
    }
}

#[cfg(test)]
mod tests_e8 {
    use super::*;

    #[test]
    fn e8_consommation_stun() {
        assert_eq!(batterie_apres_stun(89.0), None);
        assert_eq!(batterie_apres_stun(100.0), Some(10.0));
    }
}
