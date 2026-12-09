use super::super::{Game, GameState, Input};

const NB_PARAMETRES: usize = 8;

/// Gère les interactions de l'écran A11
pub fn update(game: &mut Game, input: &Input) {
    // TAB : passer au paramètre suivant 
    if input.tab {
        game.customize_focus = (game.customize_focus + 1) % NB_PARAMETRES;
    }

    // + ou - : modifier la valeur du paramètre
    let plus = input.character == Some('+');
    let moins = input.character == Some('-');

    if plus || moins {
        let s = &mut game.settings;

        // pour chaque ligne : (valeur, pas, plus?, minimum, maximum)
        match game.customize_focus {
            0 => s.zombie_speed = ajuster(s.zombie_speed, 1.0, plus, 1.0, 20.0),
            1 => s.human_speed = ajuster(s.human_speed, 1.0, plus, 1.0, 20.0),
            2 => {
                s.initial_zombie_delay_secs =
                    ajuster(s.initial_zombie_delay_secs as f32, 1.0, plus, 3.0, 60.0) as u64
            }
            3 => s.music_volume = ajuster(s.music_volume, 0.1, plus, 0.0, 1.0),
            4 => s.effects_volume = ajuster(s.effects_volume, 0.1, plus, 0.0, 1.0),
            5 => s.beam_length = ajuster(s.beam_length, 1.0, plus, 2.0, 20.0),
            6 => s.beam_angle = ajuster(s.beam_angle, 10.0, plus, 30.0, 180.0),
            7 => {
                s.points_to_win =
                    ajuster(s.points_to_win as f32, 50.0, plus, 100.0, 2000.0) as u32
            }
            _ => {}
        }
    }

    if plus || moins {
        log::debug!(target: "m11", "[A11] fiche modifiée : {:?}", game.settings);
    }

    // ENTER : on valide les paramètres
    if input.enter {
        game.set_state(GameState::Lobby);
    }
}

/// diminue une valeur d'un pas
fn ajuster(valeur: f32, pas: f32, plus: bool, minimum: f32, maximum: f32) -> f32 {
    let nouvelle_valeur = if plus { valeur + pas } else { valeur - pas };
    nouvelle_valeur.clamp(minimum, maximum)
}

