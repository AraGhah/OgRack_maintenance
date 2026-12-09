use crate::board::Board;
use crate::game::build_leaderboard;
use crate::message::Message;
use crate::server::Server;
use crate::settings::Settings;
/// Monde dans lequel les joueurs évoluent.
///
/// Le monde est autoritaire en ce sens qu'il détient la vérité sur l'état général de
/// la simulation.
///
/// Il est responsable de la gestion de tout ce qui se passe dans la simulation et
/// diffuse les informations aux clients connectés. La simulation communique avec les
/// joueurs via le serveur qui agit comme intermédiaire entre le monde et les clients.
///
/// La simulation s'exécute dans son propre fil d'exécution
///
use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const WORLD_TICK: Duration = Duration::from_millis(20);
//const INITIAL_ZOMBIE_DELAY: Duration = Duration::from_secs(10);
const ZOMBIFY_RETRY_INTERVAL: Duration = Duration::from_millis(500);
const DELAI_APPARITION_PILE: Duration = Duration::from_secs(10);
const DELAI_ENVOI_PILES: Duration = Duration::from_millis(500);
const DELAI_APPARITION_ANTIDOTE: Duration = Duration::from_secs(90);
const DUREE_ANTIDOTE: Duration = Duration::from_secs(10);
const DELAI_APPARITION_RADAR: Duration = Duration::from_secs(10);

// bareme des points
const POINTS_PER_SURVIVAL_SECOND: u32 = 10;
const MAX_SURVIVAL_SECS: u32 = 60; // plafond de 600 points de survie
const POINTS_PER_CAPTURE: u32 = 120;
const LAST_HUMAN_BONUS: u32 = 100;
const INITIAL_ZOMBIE_BASE_POINTS: u32 = 150; // remplace les points de survie du zombie 0
const INITIAL_ZOMBIE_FIRST_CAPTURE_BONUS: u32 = 60;
const MIN_HUMANS_FOR_LAST_HUMAN_BONUS: usize = 2; // humains qui restent apres le choix du zombie 0
const SCOREBOARD_RESEND_INTERVAL: Duration = Duration::from_millis(500);
//const POINTS_POUR_GAGNER: u32 = 500;
const PAUSE_ENTRE_MANCHES: Duration = Duration::from_secs(5);
const INTERVALLE_ENVOI_MANCHE: Duration = Duration::from_millis(500);

#[derive(Default)]
struct PlayerState {
    position: Option<(usize, usize)>,
    is_zombie: bool,
    is_ready: bool,
    is_host: bool,
    nombre_recharges: usize,
    radar_scan_id: usize,
    radar_scan_manche: usize,
    radar_zombies: Vec<(usize, usize)>,
}

/// Donnees de la manche en cours, videes au debut de chaque manche
#[derive(Default)]
struct RoundTracking {
    round_started: Option<Instant>,
    initial_zombie: Option<String>,
    infected_at: HashMap<String, Duration>,
    captures_by_zombie: HashMap<String, u32>,
}

impl RoundTracking {
    /// Temps ecoule entre le debut de la manche et l'instant now
    fn elapsed_at(&self, now: Instant) -> Duration {
        self.round_started
            .map_or(Duration::ZERO, |started| now.duration_since(started))
    }

    /// Vrai si id est le zombie 0 de la manche
    fn is_initial_zombie(&self, id: &str) -> bool {
        self.initial_zombie.as_deref() == Some(id)
    }
}

/// Pointage de la partie avec les points cumules, la manche en cours et le classement
/// a renvoyer pendant la pause. C10 a juste besoin de start_round et finish_round
#[derive(Default)]
struct Scoring {
    total_scores: HashMap<String, u32>,
    round: RoundTracking,
    scoreboard_to_resend: Option<(Message, Instant)>,
}

impl Scoring {
    /// Commence une manche et arrete de renvoyer le classement precedent
    fn start_round(&mut self, now: Instant) {
        self.round = RoundTracking {
            round_started: Some(now),
            ..RoundTracking::default()
        };
        self.scoreboard_to_resend = None;
    }

    /// Garde le zombie 0 de la manche
    fn record_initial_zombie(&mut self, id: &str) {
        self.round.initial_zombie = Some(id.to_string());
    }

    /// Garde le zombie qui a fait la capture et le moment ou l'humain a ete infecte
    fn record_capture(&mut self, human: String, zombie: String, now: Instant) {
        let elapsed = self.round.elapsed_at(now);
        *self.round.captures_by_zombie.entry(zombie).or_insert(0) += 1;
        self.round.infected_at.insert(human, elapsed);
    }

    /// Termine la manche, calcule les points, les ajoute aux totaux et envoie le classement
    /// trie a tous les joueurs. Si on l'appelle encore avant start_round ca ne fait rien,
    /// donc C10 peut l'appeler a chaque tick
    #[allow(dead_code)] // C10 va l'appeler plus tard
    fn finish_round(
        &mut self,
        round: usize,
        players: &HashMap<String, PlayerState>,
        server: &Server,
    ) -> io::Result<()> {
        if self.scoreboard_to_resend.is_some() {
            return Ok(()); // la manche est deja finie
        }

        let now = Instant::now();
        let round_stats = collect_round_stats(players, &self.round, self.round.elapsed_at(now));
        let entries = compute_round_scores(&round_stats)
            .into_iter()
            .map(|(id, round_points)| {
                let total = self.total_scores.entry(id.clone()).or_insert(0);
                *total += round_points;
                (id, round_points, *total)
            })
            .collect();

        let scoreboard = Message::S2CScoreboard {
            round,
            entries: build_leaderboard(entries)
                .into_iter()
                .map(|entry| (entry.id, entry.round_points, entry.total_points))
                .collect(),
        };
        send_to_all(server, players, &scoreboard)?;
        self.scoreboard_to_resend = Some((scoreboard, now));
        Ok(())
    }

    /// Renvoie le classement aux 500 ms pendant la pause au cas ou un paquet UDP se perd
    fn resend_scoreboard(
        &mut self,
        players: &HashMap<String, PlayerState>,
        server: &Server,
        now: Instant,
    ) -> io::Result<()> {
        if let Some((scoreboard, last_sent)) = &mut self.scoreboard_to_resend
            && now.duration_since(*last_sent) >= SCOREBOARD_RESEND_INTERVAL
        {
            send_to_all(server, players, scoreboard)?;
            *last_sent = now;
        }
        Ok(())
    }
}

/// Stats d'un joueur pour une manche
struct PlayerRoundStats {
    id: String,
    survival_secs: u32,
    captures: u32,
    is_initial_zombie: bool,
    is_last_human: bool,
}

pub struct World {
    shutdown: mpsc::Sender<()>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl World {
    pub fn start(server: Arc<Server>, settings: Settings) -> Self {
        let (shutdown_tx, shutdown_rx) = mpsc::channel();
        let worker = thread::spawn(move || run(server, shutdown_rx, settings));

        Self {
            shutdown: shutdown_tx,
            worker: Some(worker),
        }
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = self.shutdown.send(());

        if let Some(worker) = self.worker.take() {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(error)) => eprintln!("Arrêt de la simulation avec erreur: {error}"),
                Err(_) => eprintln!("Panique du fil d'exécution de la simulation"),
            }
        }
    }
}

/// Fil d'exécution de la simulation
fn run(server: Arc<Server>, shutdown: Receiver<()>, settings: Settings) -> io::Result<()> {
    let mut players = HashMap::<String, PlayerState>::new();
    let mut pending_zombifications = HashMap::<String, Instant>::new();
    let mut simulation_started = None;
    let mut initial_zombie_selected = false;
    let mut game_started = false;
    let mut numero_manche: usize = 1;
    let mut manche_finie = false;
    let mut debut_pause: Option<Instant> = None;
    let mut dernier_envoi_manche: Option<Instant> = None;
    let mut previous_initial_zombie: Option<String> = None;

    let mut scoring = Scoring::default(); // A6 pointage de la partie

    let board = Board::new();

    let mut piles: Vec<(usize, usize)> = Vec::new();
    let mut derniere_apparition_pile = Instant::now();
    let mut version_piles = 0;
    let mut dernier_envoi_piles = Instant::now();
    let mut radar_position: Option<(usize, usize)> = None;
    let mut radar_version: usize = 0;
    let mut derniere_apparition_radar = Instant::now();

    let mut antidote: Option<(usize, usize)> = None;
    let mut derniere_apparition_antidote = Instant::now();
    let mut version_antidote = 0;
    let mut dernier_envoi_antidote = Instant::now();
    loop {
        match shutdown.try_recv() {
            Ok(()) | Err(TryRecvError::Disconnected) => return Ok(()),
            Err(TryRecvError::Empty) => {}
        }

        while let Some(message) = server.receive()? {
            match message {
                Message::C2SPosition { id, x, y } => {
                    if debut_pause.is_none() && !manche_finie {
                        if board.is_empty_tile(x, y) {
                            let player = players.entry(id.clone()).or_default();
                            let previous_position = player.position;

                            player.position = Some((x, y));
                            if game_started
                                && !player.is_zombie
                                && !pending_zombifications.contains_key(&id)
                            {
                                if let Some(index) =
                                    piles.iter().position(|position| *position == (x, y))
                                {
                                    piles.remove(index);
                                    player.nombre_recharges += 1;
                                    version_piles += 1;
                                }
                            }

                            if position_needs_broadcast(previous_position, (x, y)) {
                                let peut_ramasser_radar = game_started
                                    && !player.is_zombie
                                    && !pending_zombifications.contains_key(&id)
                                    && radar_position == Some((x, y));

                                if peut_ramasser_radar {
                                    radar_position = None;
                                    radar_version += 1;

                                    let positions_zombies: Vec<(usize, usize)> = players
                                        .iter()
                                        .filter(|(joueur_id, joueur)| {
                                            joueur.is_zombie
                                                || pending_zombifications.contains_key(*joueur_id)
                                        })
                                        .map(|(_, joueur)| joueur.position)
                                        .filter(|position| position.is_some())
                                        .map(|position| position.unwrap())
                                        .collect();

                                    if let Some(joueur) = players.get_mut(&id) {
                                        joueur.radar_scan_id += 1;
                                        joueur.radar_scan_manche = numero_manche;
                                        joueur.radar_zombies = positions_zombies;
                                    }
                                }
                                let update = Message::S2CPosition {
                                    id: id.clone(),
                                    x,
                                    y,
                                };

                                server.send_to_all_except(&id, &update)?;
                            }
                        }
                    }
                }

                Message::C2SStun { id, cible, manche } => {
                    if game_started
                        && debut_pause.is_none()
                        && !manche_finie
                        && manche == numero_manche
                    {
                        let est_humain = players.get(&id).is_some_and(|player| !player.is_zombie)
                            && !pending_zombifications.contains_key(&id);

                        let est_zombie = players.get(&cible).is_some_and(|player| player.is_zombie);

                        if est_humain && est_zombie {
                            server.send_to_one(&cible, &Message::S2CStun { manche })?;
                        }
                    }
                }

                Message::C2SZombieState { id, is_zombie } => {
                    if debut_pause.is_none() && !manche_finie {
                        let player = players.entry(id.clone()).or_default();
                        let state_changed = player.is_zombie != is_zombie;

                        player.is_zombie = is_zombie;

                        if is_zombie {
                            pending_zombifications.remove(&id); //remove les joueurs en attente de zombification
                        }

                        if state_changed {
                            let update = Message::S2CZombieState {
                                id: id.clone(),
                                is_zombie,
                            };
                            server.send_to_all_except(&id, &update)?;
                        }
                    }
                }
                Message::C2SLobbyState {
                    id,
                    is_ready,
                    is_host,
                } => {
                    let is_new_player = !players.contains_key(&id);

                    let previous_players = if is_new_player {
                        players
                            .iter()
                            .filter(|(player_id, _)| *player_id != &id)
                            .map(|(player_id, player)| {
                                (player_id.clone(), player.is_ready, player.is_host)
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };

                    let player = players.entry(id.clone()).or_default(); // Get or create the player state
                    let state_changed = player.is_ready != is_ready || player.is_host != is_host;

                    player.is_ready = is_ready;
                    player.is_host = is_host;

                    for (player_id, ready, host) in previous_players {
                        server.send_to_one(
                            &id,
                            &Message::S2CLobbyPlayer {
                                id: player_id,
                                is_ready: ready,
                                is_host: host,
                            },
                        )?;
                    }

                    let update = Message::S2CLobbyPlayer {
                        id: id.clone(),
                        is_ready,
                        is_host,
                    };

                    if is_new_player || state_changed {
                        for player_id in players.keys() {
                            server.send_to_one(player_id, &update)?;
                        }
                    } else {
                        server.send_to_one(&id, &update)?;
                    }
                }

                Message::S2CPlayerLeft { id } => {
                    if remove_player(&mut players, &mut pending_zombifications, &id) {
                        server
                            .send_to_all_except(&id, &Message::S2CPlayerLeft { id: id.clone() })?;
                    }
                }

                Message::C2SStartGame { id } => {
                    if !game_started && can_start_game(&id, &players) {
                        let mut positions = Vec::new();

                        //Calculer une position pour chaque joueur
                        for _ in 0..players.len() {
                            match board.initial_position(&positions) {
                                //trouver une position pour chaque joueur
                                Some(position) => positions.push(position),
                                None => {
                                    eprintln!(
                                        "Impossible de trouver une position initiale pour un joueur"
                                    );
                                    break;
                                }
                            }
                        }

                        //Ne pas demarrer si un joueur na pas de tuile
                        if positions.len() != players.len() {
                            eprintln!("Pas assez de tuiles libres");
                            continue;
                        }

                        let mut index = 0;
                        for player in players.values_mut() {
                            player.position = Some(positions[index]);
                            index += 1;
                        }
                        simulation_started = Some(Instant::now());
                        scoring.start_round(Instant::now());
                        server.set_game_started(Some(players.keys().cloned().collect()))?;
                        game_started = true;
                        derniere_apparition_antidote = Instant::now();
                        derniere_apparition_pile = Instant::now();
                    }

                    if game_started && debut_pause.is_none() && !manche_finie {
                        for player_id in players.keys() {
                            server.send_to_one(player_id, &Message::S2CSettings { settings })?; // M11 : la fiche de l'hôte
                            server.send_to_one(player_id, &Message::S2CStartGame)?;
                        }
                    }
                }
                Message::C2SObstacles { id } => {
                    let obstacles = board.serialize();

                    for (partie, morceau) in obstacles.as_bytes().chunks(1200).enumerate() {
                        server.send_to_one(
                            &id,
                            &Message::S2CObstacles {
                                partie,
                                obstacles: String::from_utf8_lossy(morceau).to_string(),
                            },
                        )?;
                    }

                    for (player_id, player) in &players {
                        match player.position {
                            Some((x, y)) => {
                                server.send_to_one(
                                    &id,
                                    &Message::S2CPosition {
                                        id: player_id.clone(),
                                        x,
                                        y,
                                    },
                                )?;
                            }

                            None => {}
                        }
                        server.send_to_one(
                            &id,
                            &Message::S2CZombieState {
                                id: player_id.clone(),
                                is_zombie: player.is_zombie,
                            },
                        )?;
                    }
                }
                _ => {}
            }
        }

        let now: Instant = Instant::now();

        if game_started && debut_pause.is_none() && !manche_finie {
            let mut pending_ids: HashSet<String> = pending_zombifications.keys().cloned().collect();

            if !initial_zombie_selected
                && simulation_started
                    .is_some_and(|started| started.elapsed() >= Duration::from_secs(settings.initial_zombie_delay_secs))
                && let Some(id) = choose_initial_zombie(
                    &players,
                    &pending_ids,
                    previous_initial_zombie.as_ref().map(|name| name.as_str()),
                )
            {
                server.send_to_one(&id, &Message::S2CZombify)?;

                pending_zombifications.insert(id.clone(), Instant::now());
                scoring.record_initial_zombie(&id);
                pending_ids.insert(id.clone());

                previous_initial_zombie = Some(id);

                initial_zombie_selected = true;
            }

            let capture_time = Instant::now(); // A6 meme moment pour toutes les captures du meme tick

            for (id, zombie_id) in find_zombification_candidates(&players, &pending_ids) {
                server.send_to_one(&id, &Message::S2CZombify)?;
                pending_zombifications.insert(id.clone(), Instant::now());
                scoring.record_capture(id, zombie_id, capture_time);
            }

            for (id, last_sent) in &mut pending_zombifications {
                if last_sent.elapsed() >= ZOMBIFY_RETRY_INTERVAL {
                    server.send_to_one(id, &Message::S2CZombify)?;

                    *last_sent = Instant::now();
                }
            }
            // C10 : fin de manche lorsqu'il ne reste que des zombies
            if initial_zombie_selected
                && pending_zombifications.is_empty()
                && all_players_are_zombies(&players)
            {
                scoring.finish_round(numero_manche, &players, &server)?;

                debut_pause = Some(now);

                manche_finie = false;

                for score in scoring.total_scores.values() {
                    if *score >= settings.points_to_win {
                        manche_finie = true;
                        break;
                    }
                }
            }
        }

        scoring.resend_scoreboard(&players, &server, now)?; // A6
        if let Some(debut) = debut_pause
            && !manche_finie
            && now.duration_since(debut) >= PAUSE_ENTRE_MANCHES
        {
            let mut ids: Vec<String> = Vec::new();
            for id in players.keys() {
                ids.push(id.clone());
            }
            ids.sort();

            let mut positions = Vec::new();

            for _ in &ids {
                match board.initial_position(&positions) {
                    Some(position) => positions.push(position),
                    None => break,
                }
            }

            if positions.len() == ids.len() {
                for (index, id) in ids.iter().enumerate() {
                    if let Some(player) = players.get_mut(id) {
                        player.position = Some(positions[index]);
                        player.is_zombie = false;
                    }
                }

                pending_zombifications.clear();
                initial_zombie_selected = false;
                numero_manche += 1;
                simulation_started = Some(now);
                scoring.start_round(now);
                debut_pause = None;
                dernier_envoi_manche = None;
            }
        }

        if game_started
            && dernier_envoi_manche
                .is_none_or(|dernier| now.duration_since(dernier) >= INTERVALLE_ENVOI_MANCHE)
        {
            let mut etat: u8 = 0;

            if manche_finie {
                etat = 2;
            } else if debut_pause.is_some() {
                etat = 1;
            }

            let meilleur_score = scoring.total_scores.values().copied().max();

            for (id, player) in &players {
                if let Some((x, y)) = player.position {
                    let gagnant = manche_finie
                        && meilleur_score.is_some()
                        && scoring.total_scores.get(id).copied() == meilleur_score;

                    server.send_to_one(
                        id,
                        &Message::S2CManche {
                            numero: numero_manche,
                            etat,
                            x,
                            y,
                            gagnant,
                        },
                    )?;

                    for (autre_id, autre_joueur) in &players {
                        if autre_id == id {
                            continue;
                        }

                        if let Some((x, y)) = autre_joueur.position {
                            server.send_to_one(
                                id,
                                &Message::S2CPosition {
                                    id: autre_id.clone(),
                                    x,
                                    y,
                                },
                            )?;
                        }

                        server.send_to_one(
                            id,
                            &Message::S2CZombieState {
                                id: autre_id.clone(),
                                is_zombie: autre_joueur.is_zombie,
                            },
                        )?;
                    }
                }
            }
            dernier_envoi_manche = Some(now);
            let max_piles = players.len() / 2;

            if piles.len() < max_piles
                && derniere_apparition_pile.elapsed() >= DELAI_APPARITION_PILE
            {
                if let Some(position) = board.random_empty_tile() {
                    if !piles.contains(&position)
                        && !players
                            .values()
                            .any(|player| player.position == Some(position))
                    {
                        piles.push(position);
                        derniere_apparition_pile = Instant::now();
                        version_piles += 1;
                    }
                }
            }

            if radar_position.is_none()
                && derniere_apparition_radar.elapsed() >= DELAI_APPARITION_RADAR
            {
                if let Some(position) = board.random_empty_tile() {
                    let mut position_occupee = false;

                    for joueur in players.values() {
                        if joueur.position == Some(position) {
                            position_occupee = true;
                            break;
                        }
                    }

                    if !position_occupee && !piles.contains(&position) {
                        radar_position = Some(position);
                        radar_version += 1;
                        derniere_apparition_radar = Instant::now();
                    }
                }
            }

            if dernier_envoi_piles.elapsed() >= DELAI_ENVOI_PILES {
                for (id, player) in &players {
                    server.send_to_one(
                        id,
                        &Message::S2CPiles {
                            piles: piles.clone(),
                            version: version_piles,
                            recharges: player.nombre_recharges,
                        },
                    )?;
                    server.send_to_one(
                        id,
                        &Message::S2CRadar {
                            position: radar_position,
                            version: radar_version,
                            scan_id: player.radar_scan_id,
                            manche: player.radar_scan_manche,
                            zombies: player.radar_zombies.clone(),
                        },
                    )?;
                }

                dernier_envoi_piles = Instant::now();
            } // modification AI
        }

        if game_started {
            if antidote.is_some() {
                if derniere_apparition_antidote.elapsed() >= DUREE_ANTIDOTE {
                    antidote = None;
                    version_antidote += 1;
                }
            } else {
                if derniere_apparition_antidote.elapsed() >= DELAI_APPARITION_ANTIDOTE {
                    if let Some(position) = board.random_empty_tile() {
                        let case_occupee = players
                            .values()
                            .any(|player| player.position == Some(position));

                        if !piles.contains(&position) && !case_occupee {
                            antidote = Some(position);
                            version_antidote += 1;
                            derniere_apparition_antidote = Instant::now();
                        }
                    }
                }
            }
        }

        if game_started {
            if dernier_envoi_antidote.elapsed() >= Duration::from_millis(500) {
                let message = Message::S2CAntidote {
                    position: antidote,
                    version: version_antidote,
                };

                send_to_all(&server, &players, &message)?;

                dernier_envoi_antidote = Instant::now();
            }
        }

        thread::sleep(WORLD_TICK);
    }
}

/// Retire un joueur de la simulation
fn remove_player(
    players: &mut HashMap<String, PlayerState>,
    pending_zombifications: &mut HashMap<String, Instant>,
    id: &str,
) -> bool {
    pending_zombifications.remove(id);
    players.remove(id).is_some()
}

/// Détermine si la partie peut être lancée
///
/// Une partie peut être lancée par le joueur qui héberge la partie si tous les
/// joueurs sont prêts.
fn can_start_game(requester_id: &str, players: &HashMap<String, PlayerState>) -> bool {
    !players.is_empty()
        && players
            .get(requester_id)
            .is_some_and(|player| player.is_host)
        && players.values().all(|player| player.is_ready)
}
/// Vérifie s'il ne reste que des zombies, ce qui termine la manche (C10)
fn all_players_are_zombies(players: &HashMap<String, PlayerState>) -> bool {
    !players.is_empty() && players.values().all(|player| player.is_zombie)
}
/// Vérifie s'il faut diffuser un changement de position
fn position_needs_broadcast(
    previous_position: Option<(usize, usize)>,
    new_position: (usize, usize),
) -> bool {
    previous_position != Some(new_position)
}

/// Sélectionne le personnage qui deviendra le permier zombie
fn choose_initial_zombie(
    players: &HashMap<String, PlayerState>,
    pending: &HashSet<String>,
    previous_initial_zombie: Option<&str>,
) -> Option<String> {
    let available_player: Vec<&String> = players
        .iter()
        .filter(|(id, player)| {
            !player.is_zombie
                && !pending.contains(*id)
                && previous_initial_zombie != Some(id.as_str())
        })
        .map(|(id, _)| id)
        .collect();

    if available_player.is_empty() {
        return None;
    }

    let index = rand::random_range(0..available_player.len());

    Some(available_player[index].clone())
}
/// Trouve les personnages qui partagent la même position qu'un zombie
/// A6 donne aussi le zombie qui fait la capture, le plus petit id si plusieurs zombies sont la
fn find_zombification_candidates(
    players: &HashMap<String, PlayerState>,
    pending: &HashSet<String>,
) -> Vec<(String, String)> {
    players
        .iter()
        .filter_map(|(id, player)| {
            let position = player.position?;

            if player.is_zombie || pending.contains(id) {
                return None;
            }

            players
                .iter()
                .filter(|(_, other)| other.is_zombie && other.position == Some(position))
                .map(|(zombie_id, _)| zombie_id)
                .min()
                .map(|zombie_id| (id.clone(), zombie_id.clone()))
        })
        .collect()
}

/// Envoie le meme message a tous les joueurs de la partie
fn send_to_all(
    server: &Server,
    players: &HashMap<String, PlayerState>,
    message: &Message,
) -> io::Result<()> {
    for player_id in players.keys() {
        server.send_to_one(player_id, message)?;
    }
    Ok(())
}

/// Ramasse les stats de chaque joueur pour la manche qui finit
fn collect_round_stats(
    players: &HashMap<String, PlayerState>,
    tracking: &RoundTracking,
    round_elapsed: Duration,
) -> Vec<PlayerRoundStats> {
    let last_human = find_last_human(players, tracking);

    players
        .keys()
        .map(|id| PlayerRoundStats {
            id: id.clone(),
            survival_secs: tracking
                .infected_at
                .get(id)
                .copied()
                .unwrap_or(round_elapsed)
                .as_secs() as u32,
            captures: tracking.captures_by_zombie.get(id).copied().unwrap_or(0),
            is_initial_zombie: tracking.is_initial_zombie(id),
            is_last_human: last_human == Some(id),
        })
        .collect()
}

/// Trouve l'humain qui gagne le bonus du dernier humain s'il y en a un
fn find_last_human<'a>(
    players: &'a HashMap<String, PlayerState>,
    tracking: &'a RoundTracking,
) -> Option<&'a String> {
    let humans_after_initial_zombie =
        players.len() - usize::from(tracking.initial_zombie.is_some());
    if humans_after_initial_zombie < MIN_HUMANS_FOR_LAST_HUMAN_BONUS {
        return None;
    }

    // humains encore en vie, pas le zombie 0 et pas attrapes pendant la manche
    let mut survivors = players
        .keys()
        .filter(|id| !tracking.is_initial_zombie(id) && !tracking.infected_at.contains_key(*id));
    match (survivors.next(), survivors.next()) {
        // fin du temps avec un seul humain vivant
        (Some(survivor), None) => Some(survivor),
        // fin du temps avec 2 humains ou plus, personne n'a le bonus
        (Some(_), Some(_)) => None,
        // tous attrapes, le dernier attrape
        (None, _) => find_last_caught(&tracking.infected_at),
    }
}

/// Trouve le dernier joueur attrape sauf si deux ont ete attrapes au meme tick
fn find_last_caught(infected_at: &HashMap<String, Duration>) -> Option<&String> {
    let last_time = infected_at.values().max()?;
    let mut last_caught = infected_at
        .iter()
        .filter(|(_, time)| *time == last_time)
        .map(|(id, _)| id);
    match (last_caught.next(), last_caught.next()) {
        (Some(id), None) => Some(id),
        _ => None, // deux attrapes au meme tick donc personne n'a le bonus
    }
}

/// Calcule les points de la manche de chaque joueur, tries du plus grand au plus petit
/// et par id quand c'est egal
fn compute_round_scores(players: &[PlayerRoundStats]) -> Vec<(String, u32)> {
    let mut scores: Vec<(String, u32)> = players
        .iter()
        .map(|player| {
            let survival_points = if player.is_initial_zombie {
                INITIAL_ZOMBIE_BASE_POINTS
            } else {
                player.survival_secs.min(MAX_SURVIVAL_SECS) * POINTS_PER_SURVIVAL_SECOND
            };

            let mut points = survival_points + player.captures * POINTS_PER_CAPTURE;
            if player.is_initial_zombie && player.captures > 0 {
                points += INITIAL_ZOMBIE_FIRST_CAPTURE_BONUS;
            }
            if player.is_last_human {
                points += LAST_HUMAN_BONUS;
            }
            (player.id.clone(), points)
        })
        .collect();

    scores.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    scores
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stats(
        id: &str,
        survival_secs: u32,
        captures: u32,
        is_initial_zombie: bool,
        is_last_human: bool,
    ) -> PlayerRoundStats {
        PlayerRoundStats {
            id: id.to_string(),
            survival_secs,
            captures,
            is_initial_zombie,
            is_last_human,
        }
    }

    // A6 manche 1 du tableau de la decision 2
    #[test]
    fn a6_points_de_la_manche_1() {
        let players = [
            stats("Alice", 10, 2, true, false),
            stats("Bob", 20, 1, false, false),
            stats("Chloé", 35, 0, false, false),
            stats("David", 50, 0, false, true),
        ];
        let expected = vec![
            ("David".to_string(), 600),
            ("Alice".to_string(), 450),
            ("Chloé".to_string(), 350),
            ("Bob".to_string(), 320),
        ];
        assert_eq!(compute_round_scores(&players), expected);
    }
}
