use super::super::{Game, GameState, HostJoinFocus, Input};

/// Gère les interactions de la scène héberger/rejoindre
pub fn update(game: &mut Game, input: &Input) {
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
            && game.my_id.len() < 32
        {
            game.my_id.push(character);
            edited = true;
        }

        if input.backspace {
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
            // C9 : proposer l'adresse de sous-réseau du joueur comme adresse à modifier
            game.input_ip = crate::client::get_local_ip()
                .map(|ip| prefixe_sous_reseau(&ip))
                .unwrap_or(String::from("127.0.0.1"));
        }

        game.connection_error = None;
        game.set_state(GameState::Lobby);
    }
}
/// Renvoie le préfixe de sous-réseau d'une adresse IP C9
fn prefixe_sous_reseau(ip: &str) -> String {
    match ip.rfind('.') {
        Some(position) => ip[..=position].to_string(),
        None => String::from("127.0.0.1"),
    }
}
