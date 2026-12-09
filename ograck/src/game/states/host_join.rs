use super::super::{Game, GameState, HostJoinFocus, Input};

use rand::{Rng, RngExt};

/// Adjectifs des noms au hasard
const ADJECTIFS: [&str; 14] = [
    "brave", "calme", "rapide", "agile", "sage", "habile", "timide", "solide", "libre", "rouge",
    "jaune", "tenace", "docile", "rebelle",
];

/// NOms des animaux
const NOMS: [&str; 15] = [
    "renard", "tigre", "faucon", "panda", "loup", "hibou", "castor", "dauphin", "lynx", "corbeau",
    "chat", "lapin", "requin", "bison", "pingouin",
];

/// nombre maximal de tirages pour obtenir un nom different du nom actuel
const MAX_NAME_ATTEMPTS: usize = 10;

/// Gère les interactions de la scène héberger/rejoindre
pub fn update(game: &mut Game, input: &Input) {
    // des que la manette est utilisee, on remplace directement le "AUCUN" par hasard
    if input.gamepad_used && !game.initial_random_name_done && game.my_id.is_empty() {
        game.my_id = generer_nom_aleatoire(&game.my_id, &mut rand::rng());
        game.initial_random_name_done = true;
        game.connection_error = None;
    }

    //le bouton Y donne un autre nom peu importe sur quel choix on est
    if input.random_name {
        game.my_id = generer_nom_aleatoire(&game.my_id, &mut rand::rng());
        game.connection_error = None;
    }
    if input.tab {
        game.host_join_focus = match game.host_join_focus {
            HostJoinFocus::Identifier => HostJoinFocus::Host,
            HostJoinFocus::Host => HostJoinFocus::Join,
            HostJoinFocus::Join => HostJoinFocus::Identifier,
        };
    }

    let mut edited = false;
    if game.host_join_focus == HostJoinFocus::Identifier {
        if let Some(character) = input.character
            && crate::message::is_valid_player_id_character(character)
            && game.my_id.chars().count() < crate::message::MAX_PLAYER_ID_CHARS
        {
            game.my_id.push(character);
            edited = true;
        }

        if input.backspace_repeat {
            edited |= game.my_id.pop().is_some();
        }
    }

    if edited {
        game.connection_error = None;
    }

    if input.enter && game.host_join_focus != HostJoinFocus::Identifier {
        if !crate::message::is_valid_player_id(&game.my_id) {
            game.connection_error =
                Some("Choisissez un identifiant valide (1 à 32 caractères).".to_string());
            return;
        }

        game.is_host = game.host_join_focus == HostJoinFocus::Host;
        if game.is_host {
            game.host_ip = crate::client::get_local_ip().expect("Failed to retrieve local IP");
        } else {
            // C9 : l'adresse de sous-réseau du joueur comme adresse
            game.input_ip = crate::client::get_local_ip()
                .map(|ip| prefixe_sous_reseau(&ip))
                .unwrap_or(String::from("127.0.0.1"));
        }

        game.connection_error = None;
        //game.set_state(GameState::Lobby);

        // A11 : l'hôte passe d'abord par l'écran de personnalisation
        if game.is_host {
            game.set_state(GameState::Customize);
        } else {
            game.set_state(GameState::Lobby);
        }
        
    }
}

// Renvoie le préfixe de sous-réseau d'une adresse IP C9
fn prefixe_sous_reseau(ip: &str) -> String {
    match ip.rfind('.') {
        Some(position) => ip[..=position].to_string(),
        None => String::from("127.0.0.1"),
    }
}
/// Genere un nom composee hasard different
fn generer_nom_aleatoire(current_id: &str, rng: &mut impl Rng) -> String {
    let mut name = String::new();
    for _ in 0..MAX_NAME_ATTEMPTS {
        let adjectif = ADJECTIFS[rng.random_range(0..ADJECTIFS.len())];
        let nom = NOMS[rng.random_range(0..NOMS.len())];
        name = format!("{adjectif} {nom}");
        if name != current_id {
            break;
        }
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C9 : l'adresse est coupée après le dernier point
    #[test]
    fn c9_prefixe_sous_reseau() {
        assert_eq!(prefixe_sous_reseau("192.168.1.37"), "192.168.1.");
    }
}
