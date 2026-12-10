use crate::settings::Settings;

/// Messages échangés entre les clients et le serveur
pub const MAX_UDP_DATAGRAM_SIZE: usize = 65_507;

pub enum Message {
    // Net = messages de gestion réseau entre le serveur et le client
    NETKeepAlive {
        id: String,
    }, // ligne de vie
    NETReturnID {
        id: String,
    }, // retour d'ID
    NETRegisterID {
        id: String,
    }, // demande de réservation d'un identifiant choisi
    NETIDTaken,            // identifiant déjà utilisé
    NETServerFull,         // partie complète
    NETGameAlreadyStarted, // partie deja commencee (C11)

    // C2S = du client vers le serveur, S2C = du serveur vers le client
    C2SObstacles {
        id: String,
    }, // demande d'obstacles
    C2SPosition {
        id: String,
        x: usize,
        y: usize,
    }, // position
    C2SZombieState {
        id: String,
        is_zombie: bool,
    }, // état zombie d'un joueur
    C2SLobbyState {
        id: String,
        is_ready: bool,
        is_host: bool,
    },
    C2SStartGame {
        id: String,
    },
    S2CObstacles {
        partie: usize,
        obstacles: String,
    }, // obstacles
    S2CPosition {
        id: String,
        x: usize,
        y: usize,
    }, // position d'un joueur
    S2CZombieState {
        id: String,
        is_zombie: bool,
    }, // état zombie d'un joueur
    S2CLobbyPlayer {
        id: String,
        is_ready: bool,
        is_host: bool,
    },
    S2CStartGame,
    S2CZombify, // zombification du joueur

    S2CSettings {
        settings: Settings,
    }, // paramètres de la partie choisis par l'hôte M11/A11

    S2CPlayerLeft {
        id: String,
    }, // un joueur a quitté la partie

    NETServerAlive,    // le serveur est en vie
    NETServerShutdown, // le serveur est en train de s'arrêter

    S2CScoreboard {
        round: usize,
        entries: Vec<(String, u32, u32)>,
    }, // classement de fin de manche en mettant l'identifiant, points de la manche et le total

    S2CPiles {
        piles: Vec<(usize, usize)>,
        version: usize,
        recharges: usize,
    }, //IA

    //bloc de sc2manche genere par IA
    S2CManche {
        numero: usize,
        etat: u8,
        x: usize,
        y: usize,
        gagnant: bool,
    },

    S2CRadar {
        position: Option<(usize, usize)>,
        version: usize,
        scan_id: usize,
        manche: usize,
        zombies: Vec<(usize, usize)>,
    },
    S2CAntidote {
        position: Option<(usize, usize)>,
        version: usize,
    },
    C2SStun {
        id: String,
        cible: String,
        manche: usize,
    },

    S2CStun {
        manche: usize,
    },
}
impl Message {
    // Sérialisation ultra-simple en texte pour éviter les dépendances lourdes (Serde)
    pub fn serialize(&self) -> Vec<u8> {
        match self {
            //Message de s2cManche genere par IA
            Message::S2CManche {
                numero,
                etat,
                x,
                y,
                gagnant,
            } => format!("MANCHE|{}|{}|{}|{}|{}", numero, etat, x, y, gagnant).into_bytes(), // ligne genere par IA
            Message::S2CRadar {
                position,
                version,
                scan_id,
                manche,
                zombies,
            } => {
                let position_texte = match position {
                    Some((x, y)) => format!("{}:{}", x, y),
                    None => String::new(),
                };

                let zombies_texte = zombies
                    .iter()
                    .map(|(x, y)| format!("{}:{}", x, y))
                    .collect::<Vec<_>>()
                    .join(";");

                format!(
                    "RADAR|{}|{}|{}|{}|{}",
                    version, position_texte, scan_id, manche, zombies_texte
                )
                .into_bytes()
            }

            Message::NETKeepAlive { id } => format!("KEEP|{}", id).into_bytes(),
            Message::NETReturnID { id } => format!("RID|{}", id).into_bytes(),
            Message::NETRegisterID { id } => format!("REG|{}", id).into_bytes(),
            Message::NETIDTaken => "TAKEN".to_string().into_bytes(),
            Message::NETServerFull => "FULL".to_string().into_bytes(),
            Message::NETGameAlreadyStarted => "GAME_STARTED".to_string().into_bytes(),
            Message::C2SObstacles { id } => format!("GOBS|{}", id).into_bytes(),
            Message::C2SPosition { id, x, y } => format!("1POS|{}|{}|{}", id, x, y).into_bytes(),
            Message::C2SZombieState { id, is_zombie } => {
                format!("ZSTA|{}|{}", id, is_zombie).into_bytes()
            }
            Message::C2SLobbyState {
                id,
                is_ready,
                is_host,
            } => format!("LOBBY|{}|{}|{}", id, is_ready, is_host).into_bytes(),
            Message::C2SStartGame { id } => format!("START|{}", id).into_bytes(),
            Message::S2CObstacles { partie, obstacles } => {
                format!("ROBS|{}|{}", partie, obstacles).into_bytes()
            }
            Message::S2CPosition { id, x, y } => format!("*POS|{}|{}|{}", id, x, y).into_bytes(),
            Message::S2CZombieState { id, is_zombie } => {
                format!("*ZSTA|{}|{}", id, is_zombie).into_bytes()
            }
            Message::S2CLobbyPlayer {
                id,
                is_ready,
                is_host,
            } => format!("*LOBBY|{}|{}|{}", id, is_ready, is_host).into_bytes(),
            Message::S2CStartGame => "GAME".to_string().into_bytes(),
            Message::S2CSettings { settings } => format!(
                "SETTINGS|{}|{}|{}|{}|{}|{}|{}|{}",
                settings.zombie_speed,
                settings.human_speed,
                settings.initial_zombie_delay_secs,
                settings.music_volume,
                settings.effects_volume,
                settings.beam_length,
                settings.beam_angle,
                settings.points_to_win
            )
            .into_bytes(),
            Message::S2CZombify => "ZOMB".to_string().into_bytes(),

            Message::S2CPlayerLeft { id } => format!("*LEFT|{}", id).into_bytes(),
            Message::NETServerAlive => "SERVER_ALIVE".to_string().into_bytes(),
            Message::NETServerShutdown => "SERVER_SHUTDOWN".to_string().into_bytes(),
            Message::S2CScoreboard { round, entries } => {
                let entries = entries
                    .iter()
                    .map(|(id, round_points, total_points)| {
                        format!("{}:{}:{}", id, round_points, total_points)
                    })
                    .collect::<Vec<_>>()
                    .join(";");
                format!("SCOREBOARD|{}|{}", round, entries).into_bytes()
            }
            Message::S2CPiles {
                piles,
                version,
                recharges,
            } => {
                let positions = piles
                    .iter()
                    .map(|(x, y)| format!("{}:{}", x, y))
                    .collect::<Vec<_>>()
                    .join(";");

                format!("PILES|{}|{}|{}", version, recharges, positions).into_bytes()
            } // IA

            Message::S2CAntidote { position, version } => match position {
                Some((x, y)) => format!("ANTIDOTE|{}|{}|{}", version, x, y).into_bytes(),
                None => format!("ANTIDOTE|{}", version).into_bytes(),
            },

            Message::C2SStun { id, cible, manche } => {
                format!("STUN|{}|{}|{}", id, cible, manche).into_bytes()
            }

            Message::S2CStun { manche } => format!("*STUN|{}", manche).into_bytes(),
        }
    }

    // Désérialisation des paquets reçus
    pub fn deserialize(bytes: &[u8]) -> Option<Self> {
        let text = std::str::from_utf8(bytes).ok()?;

        let parts: Vec<&str> = text.split('|').collect();
        if parts.is_empty() {
            return None;
        }

        match parts[0] {
            //bloc de manche generee par IA
            "MANCHE" if parts.len() == 6 => {
                let numero = parts[1].parse().ok()?;
                let etat: u8 = parts[2].parse().ok()?;
                let x = parts[3].parse().ok()?;
                let y = parts[4].parse().ok()?;
                let gagnant = parts[5].parse().ok()?;

                if etat > 2 {
                    return None;
                }

                Some(Message::S2CManche {
                    numero,
                    etat,
                    x,
                    y,
                    gagnant,
                })
            } //IA se termine ici

            "RADAR" if parts.len() == 6 => {
                let version = parts[1].parse().ok()?;

                let position = if parts[2].is_empty() {
                    None
                } else {
                    Some(lire_position_radar(parts[2])?)
                };

                let scan_id = parts[3].parse().ok()?;
                let manche = parts[4].parse().ok()?;

                let mut zombies = Vec::new();

                if !parts[5].is_empty() {
                    for position in parts[5].split(';') {
                        zombies.push(lire_position_radar(position)?);
                    }
                }

                Some(Message::S2CRadar {
                    position,
                    version,
                    scan_id,
                    manche,
                    zombies,
                })
            }

            "KEEP" if parts.len() == 2 => {
                let id = parts[1].to_string();
                Some(Message::NETKeepAlive { id })
            }
            "RID" if parts.len() == 2 => {
                let id = parts[1].to_string();
                Some(Message::NETReturnID { id })
            }
            "REG" if parts.len() == 2 => Some(Message::NETRegisterID {
                id: parts[1].to_string(),
            }),
            "TAKEN" if parts.len() == 1 => Some(Message::NETIDTaken),
            "FULL" if parts.len() == 1 => Some(Message::NETServerFull),
            "GAME_STARTED" if parts.len() == 1 => Some(Message::NETGameAlreadyStarted),
            "1POS" if parts.len() == 4 => {
                let id = parts[1].to_string();
                let x = parts[2].parse().ok()?;
                let y = parts[3].parse().ok()?;
                Some(Message::C2SPosition { id, x, y })
            }
            "ZSTA" if parts.len() == 3 => {
                let id = parts[1].to_string();
                let is_zombie = parts[2].parse().ok()?;
                Some(Message::C2SZombieState { id, is_zombie })
            }
            "LOBBY" if parts.len() == 4 => Some(Message::C2SLobbyState {
                id: parts[1].to_string(),
                is_ready: parts[2].parse().ok()?,
                is_host: parts[3].parse().ok()?,
            }),
            "START" if parts.len() == 2 => Some(Message::C2SStartGame {
                id: parts[1].to_string(),
            }),
            "GOBS" if parts.len() == 2 => {
                let id = parts[1].to_string();
                Some(Message::C2SObstacles { id })
            }
            "ROBS" if parts.len() == 3 => {
                let partie = parts[1].parse().ok()?;
                let obstacles = parts[2].to_string();

                Some(Message::S2CObstacles { partie, obstacles })
            }
            "*POS" if parts.len() == 4 => {
                let id = parts[1].to_string();
                let x = parts[2].parse().ok()?;
                let y = parts[3].parse().ok()?;
                Some(Message::S2CPosition { id, x, y })
            }
            "*ZSTA" if parts.len() == 3 => {
                let id = parts[1].to_string();
                let is_zombie = parts[2].parse().ok()?;
                Some(Message::S2CZombieState { id, is_zombie })
            }
            "*LOBBY" if parts.len() == 4 => Some(Message::S2CLobbyPlayer {
                id: parts[1].to_string(),
                is_ready: parts[2].parse().ok()?,
                is_host: parts[3].parse().ok()?,
            }),
            "GAME" if parts.len() == 1 => Some(Message::S2CStartGame),
            "SETTINGS" if parts.len() == 9 => Some(Message::S2CSettings {
                settings: Settings {
                    zombie_speed: parts[1].parse().ok()?,
                    human_speed: parts[2].parse().ok()?,
                    initial_zombie_delay_secs: parts[3].parse().ok()?,
                    music_volume: parts[4].parse().ok()?,
                    effects_volume: parts[5].parse().ok()?,
                    beam_length: parts[6].parse().ok()?,
                    beam_angle: parts[7].parse().ok()?,
                    points_to_win: parts[8].parse().ok()?,
                },
            }),
            
            "ZOMB" if parts.len() == 1 => Some(Message::S2CZombify),

            "*LEFT" if parts.len() == 2 => Some(Message::S2CPlayerLeft {
                id: parts[1].to_string(),
            }),
            "SERVER_ALIVE" if parts.len() == 1 => Some(Message::NETServerAlive),
            "SERVER_SHUTDOWN" if parts.len() == 1 => Some(Message::NETServerShutdown),
            "SCOREBOARD" if parts.len() == 3 => Some(Message::S2CScoreboard {
                round: parts[1].parse().ok()?,
                entries: parse_scoreboard_entries(parts[2])?,
            }),
            "PILES" if parts.len() == 4 => {
                let version = parts[1].parse().ok()?;
                let recharges = parts[2].parse().ok()?;
                let mut piles = Vec::new();

                if !parts[3].is_empty() {
                    for position in parts[3].split(';') {
                        let coordonnees: Vec<&str> = position.split(':').collect();

                        if coordonnees.len() != 2 {
                            return None;
                        }

                        let x = coordonnees[0].parse().ok()?;
                        let y = coordonnees[1].parse().ok()?;

                        piles.push((x, y));
                    }
                }

                Some(Message::S2CPiles {
                    piles,
                    version,
                    recharges,
                })
            } // IA

            "ANTIDOTE" if parts.len() == 4 => {
                let version = parts[1].parse().ok()?;
                let x = parts[2].parse().ok()?;
                let y = parts[3].parse().ok()?;

                Some(Message::S2CAntidote {
                    position: Some((x, y)),
                    version,
                })
            }
            "ANTIDOTE" if parts.len() == 2 => {
                let version = parts[1].parse().ok()?;

                Some(Message::S2CAntidote {
                    position: None,
                    version,
                })
            }
            "STUN" if parts.len() == 4 => Some(Message::C2SStun {
                id: parts[1].to_string(),
                cible: parts[2].to_string(),
                manche: parts[3].parse().ok()?,
            }),

            "*STUN" if parts.len() == 2 => Some(Message::S2CStun {
                manche: parts[1].parse().ok()?,
            }),
            _ => None,
        }
    }
}

fn lire_position_radar(texte: &str) -> Option<(usize, usize)> {
    let coordonnees: Vec<&str> = texte.split(":").collect();
    if coordonnees.len() != 2 {
        return None;
    }
    let x = coordonnees[0].parse().ok()?;
    let y = coordonnees[1].parse().ok()?;

    Some((x, y))
}

/// Nombre maximal de caractères et non d'octets d'un identifiant
pub const MAX_PLAYER_ID_CHARS: usize = 32;

/// Lit les entrees identifiant:points de la manche:total separees par un ;
fn parse_scoreboard_entries(text: &str) -> Option<Vec<(String, u32, u32)>> {
    if text.is_empty() {
        return Some(Vec::new());
    }

    text.split(';')
        .map(|entry| {
            let mut fields = entry.split(':');
            let id = fields.next()?.to_string();
            let round_points = fields.next()?.parse().ok()?;
            let total_points = fields.next()?.parse().ok()?;
            fields
                .next()
                .is_none()
                .then_some((id, round_points, total_points))
        })
        .collect()
}
/// Vérifie si un caractère est valide pour un identifiant de joueur
pub fn is_valid_player_id_character(character: char) -> bool {
    character.is_ascii_alphanumeric()
        || matches!(character, ' ' | '!' | '-' | '.' | '?' | '&' | ',' | '\'')
        || is_accented_letter(character)
}

/// Vérifie si un caractère appartient aux lettres latines supplémentaires autorisées
fn is_accented_letter(character: char) -> bool {
    matches!(character, 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ' | 'œ' | 'Œ')
}

/// Vérifie si un identifiant de joueur est valide
pub fn is_valid_player_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MAX_PLAYER_ID_CHARS
        && id.chars().all(is_valid_player_id_character)
}

/// Vérifie si deux identifiants de joueurs sont équivalents sans tenir compte des majuscules et des minuscules
pub fn player_ids_equivalent(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D5 : l'ancienne demande d'identifiant automatique plus reconnue
    #[test]
    fn d5_demande_id_automatique_retiree() {
        assert!(Message::deserialize(b"GID").is_none());
    }
}

#[cfg(test)]
mod tests_m2 {
    use super::*;

    #[test]
    fn m2_taille_paquet() {
        let message = Message::S2CObstacles {
            partie: 0,
            obstacles: "0".repeat(1200),
        };

        assert!(message.serialize().len() < 1400);
    }
}


#[cfg(test)]
mod tests_taghrid {
    use super::*;

    #[test]
    fn c4_identifiants_majuscules_minuscules() {
        assert!(player_ids_equivalent("albator", "Albator"));
        assert!(player_ids_equivalent("ALBATOR", "albator"));
        assert!(!player_ids_equivalent("albator", "albert"));
    }

/// C8 : Vérifie la validation des identifiants avec accents
#[test]
fn c8_identifiant_avec_accents() {
    assert!(is_valid_player_id("André"));
    assert!(is_valid_player_id("Émilie"));
    assert!(is_valid_player_id("François"));

    assert!(!is_valid_player_id("André@"));
    assert!(!is_valid_player_id(""));

    assert!(is_valid_player_id(&"é".repeat(32)));
    assert!(!is_valid_player_id(&"é".repeat(33)));
}
}