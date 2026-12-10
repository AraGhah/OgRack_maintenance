use std::collections::HashMap;

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::board::Board;
use crate::client::Client;
use crate::server::Server;
use crate::world::World;
use crate::settings::Settings;

pub mod states;

pub const WINDOW_WIDTH: usize = 1104;
pub const WINDOW_HEIGHT: usize = 736;
pub const TILE_SIZE: usize = 16;
pub const ROUNDS_PER_GAME: usize = 3; // C10 : nombre de manches dans une partie
pub const SCOREBOARD_DISPLAY_TIME: Duration = Duration::from_secs(5); // durée d'affichage du classement (A6)

pub const DUREE_BALAYAGE_RADAR: f64 = 1.0;
pub const DUREE_MARQUEUR_RADAR: f64 = 2.0;

pub const PRESENTATION_SECONDS: f32 = 3.0; // A9 : durée de l'écran de présentation
/// Les différents états du jeu
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GameState {
    Intro,
    HostJoin,
    Customize, // A11 : écran de personnalisation de l'hôte
    Lobby,
    Playing,
    Disconnected,
}

/// Champ qui a le focus dans la scène héberger/rejoindre
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HostJoinFocus {
    Identifier,
    Host,
    Join,
}

///Etat de joueur
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkingState {
    None,
    Human,
    Zombie,
}

/// Vitesses de déplacement du personnage
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MovementSpeed {
    Slow,
    Fast,
}

impl MovementSpeed {
    // M11 : les vitesses viennent des paramètres de la partie
    pub fn tiles_per_second(self, settings: &Settings) -> f32 {
        match self {
            Self::Slow => settings.zombie_speed,
            Self::Fast => settings.human_speed,
        }
    }
}

// Types de malfonction de la lampe de poche
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlitchKind {
    Coupure,     // la lampe s'eteint completement
    Vacillement, // la lumiere baisse et remonte tres vite
}

/// Tire le delai avant le prochain glitch D3, plus court quand la batterie est faible
pub fn tirer_delai_glitch(batterie: f32) -> f32 {
    if batterie > 30.0 {
        rand::random_range(10.0..=22.0)
    } else {
        rand::random_range(4.0..=10.0)
    }
}

/// Toutes les données du jeu
pub struct Game {
    state: GameState,
    intro_started_at: f64,

    pub my_id: String,
    pub connection_error: Option<String>,
    pub host_join_focus: HostJoinFocus,
    pub is_host: bool,
    pub is_ready: bool,
    pub lobby_players: HashMap<String, LobbyPlayer>,
    pub lobby_state_sent: bool,
    pub lobby_state_last_sent: f64,
    pub input_ip: String,
    // M1 : message d'erreur si l'adresse IP saisie est invalide
    pub ip_error: Option<String>,
    // M11 : paramètres de la partie (vitesses, volumes, lampe, points)
    pub settings: Settings,
    // A11 : numéro de la ligne sélectionnée pr l'écran de personnalisation 
    pub customize_focus: usize,
    // A3 
    pub quit_popup: bool,
    pub host_ip: String,

    pub is_zombie: bool,
    pub position: [f32; 2],
    pub movement_speed: MovementSpeed,
    pub movement_target: Option<(usize, usize)>,
    pub other_players: HashMap<String, (usize, usize)>,
    pub other_player_zombie_states: HashMap<String, bool>,
    // M7 : direction vers laquelle regarde chaque autre joueur
    pub other_player_directions: HashMap<String, (i32, i32)>,
    // E10 : traces de pas des zombies 
    pub footprints: Vec<((usize, usize), f64)>,
    pub last_sent_position: Option<(usize, usize)>,
    pub last_sent_zombie_state: Option<bool>,

    pub client: Option<Client>,
    pub world: Option<World>,
    pub server: Option<Arc<Server>>,
    pub board: Option<Board>,
    pub obstacles_parts: [Option<String>; 3],
    pub obstacles_requested: bool,
    pub obstacles_last_requested: f64,
    pub round: usize,
    pub game_over: bool,

    pub direction: (i32, i32),
    pub batterie: f32,
    ///
    pub piles: Vec<(usize, usize)>,
    pub version_piles: usize,
    pub nombre_recharges: usize,
    //IA
    pub antidote: Option<(usize, usize)>,
    pub version_antidote: usize,

    //IA
    pub radar_position: Option<(usize, usize)>,

    // Version de la position de l'objet reçue du serveur.
    pub radar_version: usize,

    // Dernier balayage déjà reçu.
    pub radar_dernier_scan: usize,

    // Moment où le balayage a commencé sur ce client.
    pub radar_debut: Option<Instant>,

    // Position enregistrée de chaque zombie et indication que son bip a joué.
    pub radar_zombies: Vec<((usize, usize), bool)>,
    //Se termine ici

    // vrai des que le premier nom au hasard a ete donne, pour ne le faire qu'une fois (pour A5)
    pub initial_random_name_done: bool,
    pub initial_position_received: bool,

    // classement de la derniere fin de manche, trie avec les rangs
    pub scoreboard: Vec<LeaderboardEntry>,
    // manche du classement affiche, pour ne pas relancer les 5 secondes à chaque renvoi
    pub scoreboard_round: Option<usize>,
    // moment ou le classement de cette manche a ete recu
    pub scoreboard_received_at: Option<Instant>,

    pub numero_manche: usize,
    pub etat_manche: u8,
    pub partie_gagnee: bool,
    // Malfonctions de la lampe de poche
    pub glitch_cooldown: f32,            // secondes avant le prochain glitch
    pub glitch_kind: Option<GlitchKind>, // glitch en cours ou None
    pub glitch_remaining: f32,           // secondes restantes du glitch en cours
    pub glitch_duration: f32,            // duree totale du glitch en cours
    pub frenzy_until: f64,               // E4 : fin de la frénésie zombie
    pub endurance: f32,                  // E6 : endurance du sprint (0 à 100)
    pub stun_until: f64,
}

// Une ligne du classement de fin de manche
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeaderboardEntry {
    pub rank: usize,
    pub id: String,
    pub round_points: u32,
    pub total_points: u32,
}

// Trie le classement par total decroissant, puis par identifiant, et donne le meme rang aux egalites
// Recoit la liste par valeur pour la trier sur place, sans copier les identifiants
pub fn build_leaderboard(mut entries: Vec<(String, u32, u32)>) -> Vec<LeaderboardEntry> {
    entries.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));

    let mut leaderboard: Vec<LeaderboardEntry> = Vec::with_capacity(entries.len());
    for (index, (id, round_points, total_points)) in entries.into_iter().enumerate() {
        // meme total que la ligne precedente = meme rang
        let rank = match leaderboard.last() {
            Some(previous) if previous.total_points == total_points => previous.rank,
            _ => index + 1,
        };
        leaderboard.push(LeaderboardEntry {
            rank,
            id,
            round_points,
            total_points,
        });
    }
    leaderboard
}

/// État d'un joueur dans la salle d'attente
#[derive(Clone, Copy, Default)]
pub struct LobbyPlayer {
    pub is_ready: bool,
    pub is_host: bool,
}

impl Game {
    pub fn new() -> Self {
        Self {
            state: GameState::Intro,
            intro_started_at: macroquad::time::get_time(),
            my_id: String::new(),
            connection_error: None,
            host_join_focus: HostJoinFocus::Identifier,
            is_host: true,
            is_ready: false,
            lobby_players: HashMap::new(),
            lobby_state_sent: false,
            lobby_state_last_sent: 0.0,
            input_ip: String::from("127.0.0.1"),
            settings: Settings::default(),
            customize_focus: 0,
            quit_popup: false,
            ip_error: None,
            host_ip: String::new(),
            is_zombie: false,
            position: [0.0, 0.0],
            movement_speed: MovementSpeed::Fast,
            movement_target: None,
            other_players: HashMap::new(),
            other_player_zombie_states: HashMap::new(),
            other_player_directions: HashMap::new(), //M7
            footprints: Vec::new(),
            last_sent_position: None,
            last_sent_zombie_state: None,
            client: None,
            world: None,
            server: None,
            board: None,
            obstacles_parts: [None, None, None],
            obstacles_requested: false,
            obstacles_last_requested: 0.0,
            round: 1,
            game_over: false,
            direction: (0, 0),
            batterie: 100.0,
            piles: Vec::new(),
            version_piles: 0,
            nombre_recharges: 0,
            initial_random_name_done: false,
            initial_position_received: false,
            scoreboard: Vec::new(),
            scoreboard_round: None,
            scoreboard_received_at: None,
            numero_manche: 1,
            etat_manche: 0,
            partie_gagnee: false,
            glitch_cooldown: tirer_delai_glitch(100.0), // premier delai avec la batterie pleine
            glitch_kind: None,
            glitch_remaining: 0.0,
            glitch_duration: 0.0,
            radar_position: None,
            radar_version: 0,
            radar_dernier_scan: 0,
            radar_debut: None,
            radar_zombies: Vec::new(),
            antidote: None,
            version_antidote: 0,
            frenzy_until: 0.0,
            endurance: 100.0, //  endurance du sprint (0 à 100)
            stun_until: 0.0,
        }
    }

    /// Met à jour les interactions du jeu en fonction de la scène courante
    pub fn update(&mut self, input: &Input) {
        match self.state {
            GameState::Intro => states::intro::update(self, input),
            GameState::HostJoin => states::host_join::update(self, input),
            GameState::Customize => states::customize::update(self, input),
            GameState::Lobby => states::lobby::update(self, input),
            GameState::Playing => states::playing::update(self, input),
            GameState::Disconnected => {}
        }
    }

    /// Retourne l'état du jeu
    pub fn get_state(&self) -> GameState {
        self.state
    }

    /// Renvoie le temps écoulé (secondes) depuis le début de l'intro
    pub fn intro_elapsed(&self) -> f32 {
        (macroquad::time::get_time() - self.intro_started_at) as f32
    }

    /// Change l'état du jeu
    pub fn set_state(&mut self, state: GameState) {
        self.state = state;
    }

    /// Vrai quand la lampe du joueur humain eclaire
    /// Faux pour un zombie, quand la batterie est vide ou pendant une coupure D3.
    /// E8 peut s'en servir pour savoir si le faisceau peut figer un zombie.
    pub fn est_lampe_active(&self) -> bool {
        !self.is_zombie && self.batterie > 0.0 && self.glitch_kind != Some(GlitchKind::Coupure)
    }
    
    /// D1 : compte les humains et les zombies 
    pub fn compter_humains_zombies(&self) -> (usize, usize) {
        let mut zombies = 0;

        if self.is_zombie {
            zombies += 1;
        }

        for id in self.other_players.keys() {
            if self.other_player_zombie_states.get(id) == Some(&true) {
                zombies += 1;
            }
        }

        let total = 1 + self.other_players.len();
        let humains = total - zombies;

        (humains, zombies)
    }


}


/// Entrées présentement détectées
#[derive(Default)]
pub struct Input {
    pub start: bool,
    pub enter: bool,
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub ready: bool,
    pub backspace: bool,
    // Pour la tache C5, devient vrai aux images ou la touche retour maintenu doit effacer un caractere
    pub backspace_repeat: bool,
    pub tab: bool,
    pub character: Option<char>,
    pub escape: bool,
    // Vrai pour toujours des que la manette a ete utilisee une fois (A4 qui signale pour A5)
    pub gamepad_used: bool,
    // Vrai a l'image ou le bouton Y de la manette demande un autre nom (pour A5)
    pub random_name: bool,
    pub sprint: bool, // E6 : vrai tant que le joueur humain maintient le bouton de sprint
    pub stun: bool,
}
#[cfg(test)]
mod tests {
    use super::*;

    // Alice et Bob e egalite partagent le rang 1, Chloe passe au rang 3
    #[test]
    fn a6_classement_avec_egalite() {
        let entries = vec![
            ("Alice".to_string(), 300, 750),
            ("Bob".to_string(), 450, 750),
            ("Chloé".to_string(), 200, 520),
        ];
        let expected = vec![
            LeaderboardEntry {
                rank: 1,
                id: "Alice".to_string(),
                round_points: 300,
                total_points: 750,
            },
            LeaderboardEntry {
                rank: 1,
                id: "Bob".to_string(),
                round_points: 450,
                total_points: 750,
            },
            LeaderboardEntry {
                rank: 3,
                id: "Chloé".to_string(),
                round_points: 200,
                total_points: 520,
            },
        ];
        assert_eq!(build_leaderboard(entries), expected);
    }
}
