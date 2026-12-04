use super::super::{Game, GameState, Input, PRESENTATION_SECONDS};

/// Gère les interactions de la scène titre
pub fn update(game: &mut Game, input: &Input) {
    if input.enter && game.intro_elapsed() >= PRESENTATION_SECONDS {
        game.set_state(GameState::HostJoin);
    }
}
