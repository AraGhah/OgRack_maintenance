use crate::assets::Assets;
use crate::game::{Game, GameState, HostJoinFocus, PRESENTATION_SECONDS, SCOREBOARD_DISPLAY_TIME};

use crate::board::Board;
use crate::game::GlitchKind;
use crate::game::{DUREE_BALAYAGE_RADAR, DUREE_MARQUEUR_RADAR, TILE_SIZE};
use macroquad::color::{BLACK, Color, DARKGRAY, LIGHTGRAY, ORANGE, PINK, RED, SKYBLUE, WHITE};
use macroquad::math::{Rect, vec2};
use macroquad::shapes::{draw_circle, draw_rectangle};
use macroquad::text::{TextParams, draw_text_ex, measure_text};
use macroquad::texture::{DrawTextureParams, draw_texture_ex};
use macroquad::time::get_time;
use macroquad::window::{screen_height, screen_width};

const PRESENTATION_TEXT: &str = "Les Codeurs pro présentent...";
const LOGO_SIZE: f32 = 200.0;
const PRESENTATION_FADE_SECONDS: f32 = 0.5;
const ENTER_COLOR: Color = ORANGE; //couleur choisie pour le Enter
const PROMPT_TEXT: &str = "Appuyer sur ENTER pour jouer"; //la chaine au complet
const PROMPT_SEGMENTS: [&str; 3] = ["Appuyer sur ", "ENTER", " pour jouer"]; // la chaine segmentée
const PROMPT_FONT_SIZE: u16 = 20;

// Panneau du classement en haut de l'ecran, au dessus du texte de fin de partie de C10
const SCOREBOARD_TOP: f32 = 40.0;
const SCOREBOARD_BOTTOM: f32 = 320.0;
const SCOREBOARD_MIN_WIDTH: f32 = 520.0;
const SCOREBOARD_PADDING: f32 = 24.0;
const SCOREBOARD_COLUMN_GAP: f32 = 40.0;
const SCOREBOARD_LINE_HEIGHT: f32 = 28.0;
const SCOREBOARD_FONT_SIZE: u16 = 20;
const SCOREBOARD_TITLE_FONT_SIZE: u16 = 26;
const SCOREBOARD_TITLE_OFFSET: f32 = 36.0; // du haut du panneau à la ligne du titre
const SCOREBOARD_FIRST_LINE_OFFSET: f32 = 72.0; // du haut du panneau à la première ligne
const SCOREBOARD_CORNER_RADIUS: f32 = 12.0;
const SCOREBOARD_BACKGROUND: Color = Color::new(0.0, 0.0, 0.0, 0.75); // noir à 75% d opacite

// Etiquettes au-dessus des personnages
const LABEL_FONT_SIZE: u16 = 12;
const LABEL_GAP: f32 = 4.0; // espace entre le haut du sprite et la ligne de base
const LABEL_LINE_HEIGHT: f32 = 14.0; // decalage quand deux etiquettes se touchent
const LABEL_SIDE_MARGIN: f32 = 4.0; // distance minimale avec les bords gauche et droit
const LABEL_MIN_BASELINE: f32 = 14.0; // ligne de base minimale pres du bord haut
const LABEL_MAX_CHARS: usize = 16; // au dela le nom est coupe et suivi de trois petits poitns
const ZOMBIE_LABEL_COLOR: Color = Color::new(1.0, 0.35, 0.35, 1.0); // rouge clair

/// Dessine la scène courante
///
/// L'affichage dépend de l'état du jeu et utilise les ressources fournies
/// comme argument.
pub fn draw(game: &Game, assets: &Assets) {
    match game.get_state() {
        GameState::Intro => {
            draw_intro(game, assets);
        }

        GameState::HostJoin => {
            draw_host_join(game, assets);
        }

        GameState::Customize => {
            draw_customize(game, assets);
        }

        GameState::Lobby => {
            draw_lobby(game, assets);
        }

        GameState::Playing => {
            if game.etat_manche == 2 {
                if let Some(background) = &assets.end_background {
                    draw_cover_background(background);
                }
                draw_scoreboard(game, assets);
            } else {
                draw_playing(game, assets);
            }
        }
        GameState::Disconnected => {
            draw_disconnected(assets);
        }
        
    }
    // A3 : le popup affiche sur n'import quel écran 
    if game.quit_popup {
        draw_quit_popup(assets);
    }
}


/// Dessine le popup de confirmation pour quitter (A3)
fn draw_quit_popup(assets: &Assets) {
    // fond noir transparent par-dessus tout l'écran
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.7));

    let x = screen_width() / 2.0 - 350.0;
    let y = screen_height() / 2.0 - 80.0;
    draw_rounded_filled_rectangle(x, y, 700.0, 160.0, 12.0, DARKGRAY);

    draw_text_with_outline("VOULEZ-VOUS VRAIMENT QUITTER ?", x + 40.0, y + 60.0, &assets.comic_font, 26, WHITE);
    draw_text_with_outline("ENTER : quitter      ESC : annuler", x + 120.0, y + 120.0, &assets.comic_font, 20, ORANGE);
}

///Dessine la scene de connection perdue
fn draw_disconnected(assets: &Assets) {
    if let Some(background) = &assets.disconnected_background {
        draw_cover_background(background);
    }
}

/// Dessine la scène d'introduction (écran titre)
fn draw_intro(game: &Game, assets: &Assets) {
    // A9 : présentation de l'équipe avant le titre du jeu
    if game.intro_elapsed() < PRESENTATION_SECONDS {
        draw_presentation(game, assets);
        return;
    }

    let background = match &assets.intro_background {
        Some(background) => background,
        None => return,
    };

    let frog_font = match &assets.frog_font {
        Some(font) => font,
        None => return,
    };

    draw_cover_background(background);
    let title_dims = measure_text("ograCk!", Some(frog_font), 90, 1.0);

    let title_x = (screen_width() - title_dims.width) / 2.0;
    let title_y = (screen_height() - title_dims.height) / 2.0 + title_dims.offset_y + 50.0;

    for (offset_x, offset_y) in [
        (-1.5, -1.5),
        (0.0, -1.5),
        (1.5, -1.5),
        (-1.5, 0.0),
        (1.5, 0.0),
        (-1.5, 1.5),
        (0.0, 1.5),
        (1.5, 1.5),
    ] {
        draw_text_ex(
            "ograCk!",
            title_x + offset_x,
            title_y + offset_y,
            TextParams {
                font: Some(frog_font),
                font_size: 90,
                color: BLACK,
                ..Default::default()
            },
        );
    }

    draw_text_ex(
        "ograCk!",
        title_x,
        title_y,
        TextParams {
            font: Some(frog_font),
            font_size: 90,
            color: WHITE,
            ..Default::default()
        },
    );
    draw_enter_prompt(assets);

    let fade_alpha = (1.0 - (game.intro_elapsed() - PRESENTATION_SECONDS) / 2.0).clamp(0.0, 1.0);
    if fade_alpha > 0.0 {
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::new(0.0, 0.0, 0.0, fade_alpha),
        );
    }
}

/// Dessine l'écran de présentation de l'équipe (logo et texte) avant le titre
fn draw_presentation(game: &Game, assets: &Assets) {
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), BLACK);

    let color = Color::new(1.0, 1.0, 1.0, presentation_alpha(game.intro_elapsed()));

    if let Some(logo) = &assets.team_logo {
        draw_texture_ex(
            logo,
            (screen_width() - LOGO_SIZE) / 2.0,
            screen_height() / 2.0 - LOGO_SIZE + 40.0,
            color,
            DrawTextureParams {
                dest_size: Some(vec2(LOGO_SIZE, LOGO_SIZE)),
                ..Default::default()
            },
        );
    }

    let text_dims = measure_text(PRESENTATION_TEXT, Some(&assets.comic_font), 28, 1.0);

    draw_text_with_outline(
        PRESENTATION_TEXT,
        (screen_width() - text_dims.width) / 2.0,
        screen_height() / 2.0 + 100.0,
        &assets.comic_font,
        28,
        color,
    );
}

/// Calcule l'opacité de la présentation : apparition puis disparition en fondu
fn presentation_alpha(elapsed: f32) -> f32 {
    (elapsed / PRESENTATION_FADE_SECONDS)
        .min((PRESENTATION_SECONDS - elapsed) / PRESENTATION_FADE_SECONDS)
        .clamp(0.0, 1.0)
}
// Dessine le texte qui clignote et qui a "ENTER" dans une couleur differente
fn draw_enter_prompt(assets: &Assets) {
    let alpha = (get_time() * 4.0).sin() as f32 * 0.5 + 0.5;

    let font = &assets.comic_font;
    let full_dims = measure_text(PROMPT_TEXT, Some(font), PROMPT_FONT_SIZE, 1.0);
    let widths = PROMPT_SEGMENTS
        .map(|segment| measure_text(segment, Some(font), PROMPT_FONT_SIZE, 1.0).width);

    let positions = prompt_segment_positions(screen_width(), widths);
    let y = screen_height() - 3.0 * full_dims.height;

    let white = Color::new(1.0, 1.0, 1.0, alpha);
    let highlight = Color::new(ENTER_COLOR.r, ENTER_COLOR.g, ENTER_COLOR.b, alpha);
    let colors = [white, highlight, white];

    for ((segment, x), color) in PROMPT_SEGMENTS.iter().zip(positions).zip(colors) {
        draw_text_with_outline(segment, x, y, font, PROMPT_FONT_SIZE, color);
    }
}
// Calcule la position horizontale de chaque morceau de la chaine de caractere
fn prompt_segment_positions(screen_width: f32, widths: [f32; 3]) -> [f32; 3] {
    let total: f32 = widths.iter().sum();
    let start = (screen_width - total) / 2.0;
    // Permet de mettre les chaines une apres l'autre
    [start, start + widths[0], start + widths[0] + widths[1]]
}

/// Dessine l'écran de personnalisation de l'hôte A11
fn draw_customize(game: &Game, assets: &Assets) {
    if let Some(background) = &assets.host_join_background {
        draw_cover_background(background);
    }

    draw_text_with_outline(
        "PERSONNALISATION DE LA PARTIE",
        80.0,
        100.0,
        &assets.comic_font,
        30,
        WHITE,
    );

    // A11 : une ligne par paramètre
    let s = &game.settings;
    let lignes = [
        format!("Vitesse des zombies : {} tuiles/s", s.zombie_speed),
        format!("Vitesse des humains : {} tuiles/s", s.human_speed),
        format!("Temps avant le zombie 0 : {} s", s.initial_zombie_delay_secs),
        format!("Volume de la musique : {} %", (s.music_volume * 100.0).round()),
        format!("Volume des effets sonores : {} %", (s.effects_volume * 100.0).round()),
        format!("Longueur du faisceau : {} tuiles", s.beam_length),
        format!("Angle du faisceau : {}°", s.beam_angle),
        format!("Points pour gagner : {}", s.points_to_win),
    ];

    for (index, ligne) in lignes.iter().enumerate() {
        let y = 180.0 + index as f32 * 45.0;

        let (fleche, couleur) = if index == game.customize_focus {
            ("> ", ORANGE)
        } else {
            ("  ", WHITE)
        };

        draw_text_with_outline(
            &format!("{fleche}{ligne}"),
            80.0,
            y,
            &assets.comic_font,
            22,
            couleur,
        );
    }

    draw_text_with_outline(
        "TAB : suivant     + / - : modifier     ENTER : continuer",
        80.0,
        screen_height() - 40.0,
        &assets.comic_font,
        20,
        ORANGE,
    );
}

/// Dessine la scène héberger/rejoindre
fn draw_host_join(game: &Game, assets: &Assets) {
    match &assets.host_join_background {
        Some(background) => {
            draw_cover_background(background);
        }
        None => {
            return;
        }
    }
    // étiquette identifiant, texte identifiant, boîte identifiant, héberger, joindre
    let colors = match game.host_join_focus {
        HostJoinFocus::Identifier => (WHITE, WHITE, ORANGE, DARKGRAY, DARKGRAY),
        HostJoinFocus::Host => (DARKGRAY, LIGHTGRAY, DARKGRAY, ORANGE, DARKGRAY),
        HostJoinFocus::Join => (DARKGRAY, LIGHTGRAY, DARKGRAY, DARKGRAY, ORANGE),
    };

    draw_centered_text(
        "Choisissez votre identifiant",
        screen_height() / 2.0 - 40.0,
        &assets.comic_font,
        15,
        colors.0,
    );

    let identifier = if game.my_id.is_empty() {
        String::from("aucun")
    } else {
        game.my_id.clone()
    };

    let identifier_dims = measure_text(&identifier, Some(&assets.comic_font), 25, 1.0);
    let identifier_x = (screen_width() - identifier_dims.width) / 2.0;

    draw_rounded_filled_rectangle(
        identifier_x - 10.0,
        screen_height() / 2.0 - 32.0,
        identifier_dims.width + 20.0,
        42.0,
        8.0,
        colors.2,
    );

    draw_text_with_outline(
        &identifier,
        identifier_x,
        screen_height() / 2.0,
        &assets.comic_font,
        25,
        colors.1,
    );

    if let Some(error) = &game.connection_error {
        draw_centered_text(
            error,
            screen_height() / 4.0 + 40.0,
            &assets.comic_font,
            18,
            RED,
        );
    }

    let host_dims = measure_text("Héberger", Some(&assets.comic_font), 25, 1.0);

    let host_x = screen_width() / 2.0 - 100.0 - host_dims.width;
    let host_y = screen_height() / 4.0 * 3.0;

    draw_text_with_outline("Héberger", host_x, host_y, &assets.comic_font, 25, colors.3);

    let join_x = screen_width() / 2.0 + 100.0;

    draw_text_with_outline(
        "Rejoindre",
        join_x,
        host_y,
        &assets.comic_font,
        25,
        colors.4,
    );

    draw_centered_text(
        "TAB : suivant   ENTER : sélectionner",
        screen_height() - 40.0,
        &assets.comic_font,
        16,
        WHITE,
    );
}

/// Dessine du texte de couleur avec un contour noir
fn draw_text_with_outline(
    text: &str,
    x: f32,
    y: f32,
    font: &macroquad::text::Font,
    font_size: u16,
    color: Color,
) {
    let outline_color = Color::new(BLACK.r, BLACK.g, BLACK.b, color.a);

    for (offset_x, offset_y) in [
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
        (-1.0, 0.0),
        (1.0, 0.0),
        (-1.0, 1.0),
        (0.0, 1.0),
        (1.0, 1.0),
    ] {
        draw_text_ex(
            text,
            x + offset_x,
            y + offset_y,
            TextParams {
                font: Some(font),
                font_size,
                color: outline_color,
                ..Default::default()
            },
        );
    }

    draw_text_ex(
        text,
        x,
        y,
        TextParams {
            font: Some(font),
            font_size,
            color,
            ..Default::default()
        },
    );
}

/// Dessine un texte centré horizontalement
fn draw_centered_text(
    text: &str,
    y: f32,
    font: &macroquad::text::Font,
    font_size: u16,
    color: Color,
) {
    let dims = measure_text(text, Some(font), font_size, 1.0);
    let x = (screen_width() - dims.width) / 2.0;

    draw_text_with_outline(text, x, y, font, font_size, color);
}

/// Dessine une image d'arrière-plan
fn draw_cover_background(texture: &macroquad::texture::Texture2D) {
    let scale = (screen_width() / texture.width()).max(screen_height() / texture.height());
    let background_width = texture.width() * scale;
    let background_height = texture.height() * scale;

    draw_texture_ex(
        texture,
        (screen_width() - background_width) / 2.0,
        (screen_height() - background_height) / 2.0,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(background_width, background_height)),
            ..Default::default()
        },
    );
}

/// Dessine la salle d'attente
fn draw_lobby(game: &Game, assets: &Assets) {
    match &assets.lobby_background {
        Some(background) => {
            draw_cover_background(background);
        }
        None => {
            return;
        }
    }
    let address_label = if game.is_host {
        "Partie hébergée à"
    } else {
        "Rejoindre le serveur à"
    };

    let address_label_dims = measure_text(address_label, Some(&assets.comic_font), 15, 1.0);

    draw_text_with_outline(
        address_label,
        80.0,
        screen_height() / 6.0 - (address_label_dims.height + 12.0),
        &assets.comic_font,
        15,
        WHITE,
    );

    if !game.is_host && game.client.is_none() {
        // M1 : cadre rouge si l'adresse IP est invalide
        let color_champ = if game.ip_error.is_some() { RED } else { ORANGE };

        let ip_dims = measure_text("255.255.255.255", Some(&assets.comic_font), 25, 1.0);
        draw_rounded_filled_rectangle(
            80.0 - 10.0,
            screen_height() / 6.0 - 25.0,
            ip_dims.width + 30.0,
            35.0,
            8.0,
            color_champ,
        );

        // M1 : message d'erreur sous le champ de l'adresse IP
        if let Some(error) = &game.ip_error {
            draw_text_with_outline(
                error,
                80.0,
                screen_height() / 6.0 + 30.0,
                &assets.comic_font,
                15,
                RED,
            );
        }

        let text_dims = measure_text(&game.input_ip, Some(&assets.comic_font), 25, 1.0);
        let alpha = (get_time() * 4.0).sin() as f32 * 0.5 + 0.5;
        let fade_color = Color::new(1.0, 1.0, 1.0, alpha);

        draw_text_with_outline(
            "|",
            80.0 + text_dims.width + 3.0,
            screen_height() / 6.0,
            &assets.comic_font,
            25,
            fade_color,
        ); // Copie du code du prof pour faire un curseur clignotant (appuyer sur entrer)
    }

    draw_text_with_outline(
        if game.is_host {
            &game.host_ip
        } else {
            &game.input_ip
        },
        80.0,
        screen_height() / 6.0,
        &assets.comic_font,
        25,
        WHITE,
    );

    draw_text_with_outline(
        "Joueurs",
        80.0,
        screen_height() / 3.0,
        &assets.comic_font,
        22,
        WHITE,
    );

    let mut players: Vec<_> = game.lobby_players.iter().collect();
    players.sort_by_key(|(id_a, _)| *id_a);

    for (index, (id, player)) in players.iter().enumerate() {
        let role = if player.is_host { " (Hôte)" } else { "" };

        let status = if player.is_ready {
            "Prêt"
        } else {
            "En attente"
        };

        draw_text_with_outline(
            &format!("{id}{role} - {status}"),
            80.0,
            screen_height() / 3.0 + 38.0 * (index as f32 + 1.0),
            &assets.comic_font,
            18,
            if player.is_ready { SKYBLUE } else { PINK },
        );
    }

    if game.client.is_none() {
        draw_text_with_outline(
            if game.is_host {
                "ENTER : ouvrir la salle d'attente"
            } else {
                "ENTER : rejoindre la salle d'attente"
            },
            80.0,
            screen_height() - 55.0,
            &assets.comic_font,
            18,
            WHITE,
        );

        return;
    }

    draw_text_with_outline(
        if game.is_ready {
            "ENTER : pas prêt"
        } else {
            "ENTER : prêt"
        },
        80.0,
        screen_height() - 90.0,
        &assets.comic_font,
        18,
        WHITE,
    );

    if game.is_host {
        let all_ready = !game.lobby_players.is_empty()
            && game.lobby_players.values().all(|player| player.is_ready);

        draw_text_with_outline(
            if all_ready {
                "SPACE : lancer la partie"
            } else {
                "En attente que tous les joueurs soient prêts..."
            },
            80.0,
            screen_height() - 55.0,
            &assets.comic_font,
            18,
            if all_ready { ORANGE } else { WHITE },
        );
    }
}

pub fn calculer_luminosite(game: &Game, board: &Board, x: usize, y: usize) -> f32 {
    if game.is_zombie {
        return 1.0;
    }
    let delta_x = x as f32 - game.position[0].round();
    let delta_y = y as f32 - game.position[1].round();
    let distance = (delta_x * delta_x + delta_y * delta_y).sqrt(); // code du prof
    let portee = game.settings.beam_length * (game.batterie / 100.0); //M11

    let direction_x = game.direction.0 as f32;
    let direction_y = game.direction.1 as f32;

    let direction_longueur = (direction_x * direction_x + direction_y * direction_y).sqrt();

    let produit_scalaire = delta_x * direction_x + delta_y * direction_y; // produit scalaire utiliser pour verifier si le joueur est devant ou derrière la tuile
    //let est_devant = produit_scalaire >= distance * direction_longueur * 0.7071; // limite la vision a 90 degrés devant le joueur

    // M11 : l'angle vient des paramètres 90° par défaut 45° de chaque côté
    let demi_angle = game.settings.beam_angle / 2.0;
    let limite_angle = demi_angle.to_radians().cos();
    let est_devant = produit_scalaire >= distance * direction_longueur * limite_angle;

    let mut obstacle = false;

    if est_devant && distance <= portee {
        // eu recours a l'IA pour cette partie
        let etapes = (distance * 4.0).ceil() as usize;

        for i in 1..etapes {
            let progression = i as f32 / etapes as f32;

            let case_x = (game.position[0].round() + delta_x * progression).round() as usize;
            let case_y = (game.position[1].round() + delta_y * progression).round() as usize;

            if (case_x, case_y) != (x, y) {
                if board.is_obstacle(case_x, case_y) == Some(true) {
                    obstacle = true;
                    break;
                }
            }
        }
    }

    let luminosite = if game.is_zombie {
        1.0
    } else if game.est_lampe_active() && distance <= portee && est_devant && !obstacle {
        // le glitch en cours assombrit ou fait vaciller la lumiere
        let facteur = calculer_facteur_glitch(
            game.glitch_kind,
            game.glitch_remaining,
            game.glitch_duration,
        );
        ((portee - distance) / (game.settings.beam_length - 1.0)).clamp(0.0, 1.0) * facteur //M11
    } else {
        0.0
    };

    return luminosite;
}

/// Multiplicateur de la lumiere selon le glitch en cours
/// Donne 1.0 sans glitch, 0.0 pendant une coupure et une valeur entre 0.2 et 0.85
/// qui oscille 12 fois par seconde pendant un vacillement
fn calculer_facteur_glitch(kind: Option<GlitchKind>, remaining: f32, duration: f32) -> f32 {
    match kind {
        None => 1.0,
        Some(GlitchKind::Coupure) => 0.0,
        Some(GlitchKind::Vacillement) => {
            let elapsed = duration - remaining; // temps ecoule depuis le debut du vacillement
            0.525 + 0.325 * (2.0 * std::f32::consts::PI * 12.0 * elapsed).sin()
        }
    }
}

/// Dessine la scène d'action
fn draw_playing(game: &Game, assets: &Assets) {
    let tile_size = crate::game::TILE_SIZE as f32;

    if let (Some(tiles), Some(characters)) = (&assets.tiles, &assets.characters)  {   
        if let Some(board) = &game.board {
            for y in 0..board.height {
                for x in 0..board.width {
                    let code = match board.tuile(x, y) {
                        Some(code) => code,
                        None => continue,
                    };
                    let luminosite = calculer_luminosite(game, board, x, y);

                    draw_texture_ex(
                        tiles,
                        x as f32 * TILE_SIZE as f32,
                        y as f32 * TILE_SIZE as f32,
                        Color::new(luminosite, luminosite, luminosite, 1.0),
                        //IA
                        DrawTextureParams {
                            source: Some(Rect::new(code as f32 * 16.0, 0.0, 16.0, 16.0)),
                            dest_size: Some(vec2(TILE_SIZE as f32, TILE_SIZE as f32)),
                            ..Default::default()
                        }, // se termine ici
                    );
                }
            }

            if let Some((x, y)) = game.antidote {
                let luminosite = calculer_luminosite(game, board, x, y);

                if luminosite > 0.0 {
                    draw_circle(
                        x as f32 * tile_size + 8.0,
                        y as f32 * tile_size + 8.0,
                        6.0,
                        Color::new(luminosite, 0.0, luminosite, 1.0),
                    );
                }
            }
            
            // E10 : traces de pas des zombies, de plus en plus transparentes
            if let Some(footprint) = &assets.footprint {
                let maintenant = get_time();

        

                for ((x, y), heure) in &game.footprints {
                    let luminosite = calculer_luminosite(game, board, *x, *y);

                    if luminosite == 0.0 {
                        continue;
                    }

                    let age = (maintenant - heure) as f32;
                    let opacite = 1.0 - age / 5.0;

                    draw_texture_ex(
                        footprint,
                        *x as f32 * tile_size,
                        *y as f32 * tile_size,
                        Color::new(luminosite, luminosite, luminosite, opacite),
                        DrawTextureParams {
                            dest_size: Some(vec2(tile_size, tile_size)),
                            ..Default::default()
                        },
                    );
                }
            }

            let player_tile = (
                game.position[0].round() as usize,
                game.position[1].round() as usize,
            );

            let mut labels = Vec::new(); // Etiquettes des personnages dessines

            for (x, y) in &game.piles {
                let luminosite = calculer_luminosite(game, board, *x, *y);

                if luminosite == 0.0 {
                    continue;
                }

                let taille = tile_size;

                let position_x = *x as f32 * taille;
                let position_y = *y as f32 * taille;

                let couleur = Color::new(0.4 * luminosite, luminosite, 0.2 * luminosite, 1.0);

                // Corps de la pile
                draw_rectangle(position_x + 4.0, position_y + 4.0, 8.0, 10.0, couleur);

                // Partie supérieure de la pile
                draw_rectangle(position_x + 6.0, position_y + 2.0, 4.0, 2.0, couleur);
            } // AI

            //Bloc genere par IA
            // Objet radar sur le plateau.
            if let Some((x, y)) = game.radar_position {
                let luminosite = calculer_luminosite(game, board, x, y);

                if luminosite > 0.0 {
                    let taille = TILE_SIZE as f32;

                    let centre_x = x as f32 * taille + taille / 2.0;
                    let centre_y = y as f32 * taille + taille / 2.0;

                    let couleur = Color::new(0.0, 0.8 * luminosite, luminosite, 1.0);

                    draw_circle(centre_x, centre_y, 5.0, couleur);
                }
            } //ce termine ici 
            if board.is_empty_tile(player_tile.0, player_tile.1) {
                draw_character(
                    characters,
                    (player_tile.0 * crate::game::TILE_SIZE) as f32,
                    (player_tile.1 * crate::game::TILE_SIZE) as f32,
                    WHITE,
                    game.is_zombie,
                    game.direction,
                );
                // Etiquette du joueur local et toujours en pleine couleur
                let label = player_label(&game.my_id, player_tile, game.is_zombie, 1.0, assets);
                labels.push(label);
            }

            for (id, (x, y)) in &game.other_players {
                if !board.is_empty_tile(*x, *y) {
                    continue;
                }

                let luminosite = calculer_luminosite(game, board, *x, *y);

                if luminosite == 0.0 {
                    continue;
                }
                // Etiquette de ce joueur est aussi visible que son sprite
                let is_zombie = game.other_player_zombie_states.get(id) == Some(&true);
                let direction = game.other_player_directions.get(id).copied().unwrap_or((0, 0));

                draw_character(
                    characters,
                    *x as f32 * tile_size,
                    *y as f32 * tile_size,
                    Color::new(luminosite, luminosite, luminosite, 1.0),
                    is_zombie,
                    direction,
                );
                labels.push(player_label(id, (*x, *y), is_zombie, luminosite, assets));
            }
            draw_player_labels(&labels, assets); // E12 apres tous les personnages
            dessiner_balayage_radar(game);
        } else {
            return;
        }
    }
    draw_scoreboard(game, assets); // A6
    // C10 : numéro de la manche en cours
    draw_text_with_outline(
        &format!("Manche {}", game.numero_manche),
        20.0,
        30.0,
        &assets.comic_font,
        18,
        WHITE,
    );
    
    // D1 : nombre d'humains et de zombies en haut à droite (ATH)
    let (humains, zombies) = game.compter_humains_zombies();
    let texte_d1 = format!("Humains : {}   Zombies : {}", humains, zombies);
    let largeur_d1 = measure_text(&texte_d1, Some(&assets.comic_font), 18, 1.0).width;

    draw_text_with_outline(
        &texte_d1,
        screen_width() - largeur_d1 - 20.0,
        30.0,
        &assets.comic_font,
        18,
        WHITE,
    );


    if !game.is_zombie {
        let texte = format!("Batterie : {:.0}%", game.batterie);

        let couleur = if game.batterie > 50.0 {
            macroquad::color::GREEN
        } else if game.batterie > 20.0 {
            ORANGE
        } else {
            RED
        };

        draw_text_with_outline(
            &texte,
            20.0,
            screen_height() - 20.0,
            &assets.comic_font,
            20,
            couleur,
        );
    }

    // E6 : barre d'endurance en bas à droite (ATH)
    if !game.is_zombie {
        let largeur = 150.0;
        let x = screen_width() - largeur - 20.0;
        let y = screen_height() - 30.0;

        draw_text_with_outline("Endurance", x, y - 6.0, &assets.comic_font, 16, WHITE);
        draw_rectangle(x, y, largeur, 12.0, DARKGRAY);
        draw_rectangle(x, y, largeur * game.endurance / 100.0, 12.0, SKYBLUE);
    }
}

//IA
fn dessiner_balayage_radar(game: &Game) {
    let debut = match game.radar_debut {
        Some(debut) => debut,
        None => return,
    };
    if game.is_zombie || game.etat_manche != 0 {
        return;
    }
    let temps_ecoule = debut.elapsed().as_secs_f64();
    if temps_ecoule < DUREE_BALAYAGE_RADAR {
        let progression = temps_ecoule / DUREE_BALAYAGE_RADAR;
        let position_x = progression as f32 * screen_width();

        draw_rectangle(position_x, 0.0, 3.0, screen_height(), SKYBLUE);
    }
    let largeur_plateau = crate::game::WINDOW_WIDTH as f64;

    let taille = TILE_SIZE as f64;

    for ((x, y), _) in &game.radar_zombies {
        // Moment où la barre atteint le centre de la case.
        let centre_x = (*x as f64 + 0.5) * taille;
        let moment_detection = (centre_x / largeur_plateau) * DUREE_BALAYAGE_RADAR;

        if temps_ecoule >= moment_detection
            && temps_ecoule < moment_detection + DUREE_MARQUEUR_RADAR
        {
            let centre_y = (*y as f64 + 0.5) * taille;

            draw_circle(centre_x as f32, centre_y as f32, 6.0, RED);
        }
    }
} 
/// M7 : colonne de la planche selon la direction du regard
fn colonne_direction(direction: (i32, i32)) -> f32 {
    match direction {
        (0, 1) => 0.0,   // bas
        (1, 1) => 1.0,   // bas-droite
        (1, 0) => 2.0,   // droite
        (1, -1) => 3.0,  // haut-droite
        (0, -1) => 4.0,  // haut
        (-1, -1) => 5.0, // haut-gauche
        (-1, 0) => 6.0,  // gauche
        (-1, 1) => 7.0,  // bas-gauche
        _ => 0.0,        // pas encore de direction : de face
    }
}

/// M7 : dessine un personnage selon sa direction (ligne 0 = humain, ligne 2 = zombie)
fn draw_character(
    characters: &macroquad::texture::Texture2D,
    x: f32,
    y: f32,
    color: Color,
    is_zombie: bool,
    direction: (i32, i32),
) {
    let tile_size = crate::game::TILE_SIZE as f32;
    let ligne = if is_zombie { 2.0 } else { 0.0 };

    draw_texture_ex(
        characters,
        x,
        y,
        color,
        DrawTextureParams {
            source: Some(Rect::new(colonne_direction(direction) * 16.0, ligne * 16.0, 16.0, 16.0)),
            dest_size: Some(vec2(tile_size, tile_size)),
            ..Default::default()
        },
    );
}



/*se termine ici
fn draw_tile(texture: &macroquad::texture::Texture2D, x: f32, y: f32, color: Color) {
    let tile_size = crate::game::TILE_SIZE as f32;

    draw_texture_ex(
        texture,
        x,
        y,
        color,
        DrawTextureParams {
            dest_size: Some(vec2(tile_size, tile_size)),
            ..Default::default()
        },
    );
}*/

/// Etiquette a dessiner au-dessus d'un personnage
struct PlayerLabel {
    id: String,           // vrai identifiant, sert a l'ordre des decalages
    text: String,         // texte affiche, coupe s'il est trop long
    tile: (usize, usize), // tuile du personnage
    width: f32,           // largeur du texte en pixels
    color: Color,
}

/// Prepare l'etiquette d'un personnage qui vient d'etre dessine
fn player_label(
    id: &str,
    tile: (usize, usize),
    is_zombie: bool,
    alpha: f32,
    assets: &Assets,
) -> PlayerLabel {
    let text = truncate_label(id);
    let width = measure_text(&text, Some(&assets.comic_font), LABEL_FONT_SIZE, 1.0).width;
    let color = if is_zombie { ZOMBIE_LABEL_COLOR } else { WHITE };

    PlayerLabel {
        id: id.to_string(),
        text,
        tile,
        width,
        color: color.with_alpha(alpha),
    }
}

/// Dessine toutes les etiquettes d'un coup, apres les personnages E12
fn draw_player_labels(labels: &[PlayerLabel], assets: &Assets) {
    for (label, (x, y)) in labels.iter().zip(place_labels(labels)) {
        draw_text_with_outline(
            &label.text,
            x,
            y,
            &assets.comic_font,
            LABEL_FONT_SIZE,
            label.color,
        );
    }
}

/// Garde les 16 premiers caracteres suivis de ... si l'identifiant est plus long E12
/// On coupe sur un caractere et pas sur un octet pour ne jamais couper une lettre accentuee
fn truncate_label(id: &str) -> String {
    match id.char_indices().nth(LABEL_MAX_CHARS) {
        Some((cut, _)) => format!("{}...", &id[..cut]),
        None => id.to_string(),
    }
}

/// Calcule x et la ligne de base de chaque etiquette, dans le meme ordre E12
/// Les etiquettes sont bornees aux bords gauche et droit, puis placees du plus grand au
/// plus petit identifiant en montant d'une ligne tant qu'elles touchent une etiquette deja placee
fn place_labels(labels: &[PlayerLabel]) -> Vec<(f32, f32)> {
    let tile_size = crate::game::TILE_SIZE as f32;
    let right_limit = crate::game::WINDOW_WIDTH as f32 - LABEL_SIDE_MARGIN;

    // pour chaque etiquette on garde le centre en x deja borne, la ligne de base et la largeur
    let mut boxes: Vec<(f32, f32, f32)> = labels
        .iter()
        .map(|label| {
            let sprite_center = label.tile.0 as f32 * tile_size + tile_size / 2.0;
            let left = (sprite_center - label.width / 2.0)
                .min(right_limit - label.width)
                .max(LABEL_SIDE_MARGIN);
            let baseline = label.tile.1 as f32 * tile_size - LABEL_GAP;
            (left + label.width / 2.0, baseline, label.width)
        })
        .collect();

    let mut order: Vec<usize> = (0..labels.len()).collect();
    order.sort_by(|a, b| labels[*b].id.cmp(&labels[*a].id));

    for (rank, &index) in order.iter().enumerate() {
        let placed = &order[..rank]; // celles qui viennent avant dans order
        while placed.iter().any(|&j| labels_touch(boxes[index], boxes[j])) {
            boxes[index].1 -= LABEL_LINE_HEIGHT;
        }
    }

    // le minimum pres du bord haut vient a la fin
    boxes
        .iter()
        .map(|(center_x, baseline, width)| {
            (center_x - width / 2.0, baseline.max(LABEL_MIN_BASELINE))
        })
        .collect()
}

/// Vrai si deux etiquettes se touchent E12
/// Chacune est donnee par son centre en x, sa ligne de base et sa largeur
fn labels_touch(first: (f32, f32, f32), second: (f32, f32, f32)) -> bool {
    (first.0 - second.0).abs() < (first.2 + second.2) / 2.0
        && (first.1 - second.1).abs() < LABEL_LINE_HEIGHT
}

/// Dessine le classement de fin de manche en haut de l'ecran pendant 5 secondes
fn draw_scoreboard(game: &Game, assets: &Assets) {
    let visible = game
        .scoreboard_received_at
        .is_some_and(|received| received.elapsed() < SCOREBOARD_DISPLAY_TIME);
    if !visible || game.scoreboard.is_empty() {
        return;
    }

    let font = &assets.comic_font;
    let lines: Vec<(String, String)> = game
        .scoreboard
        .iter()
        .map(|entry| {
            (
                format!("{}. {}", entry.rank, entry.id),
                format!("{} points (+{})", entry.total_points, entry.round_points),
            )
        })
        .collect();

    // le panneau s'elargit pour qu'un identifiant de 32 caracteres ne touche pas les points
    let names_width = widest_text(lines.iter().map(|(name, _)| name), font);
    let points_width = widest_text(lines.iter().map(|(_, points)| points), font);
    let width = (names_width + SCOREBOARD_COLUMN_GAP + points_width + 2.0 * SCOREBOARD_PADDING)
        .max(SCOREBOARD_MIN_WIDTH)
        .min(screen_width());
    let x = (screen_width() - width) / 2.0;

    draw_rounded_filled_rectangle(
        x,
        SCOREBOARD_TOP,
        width,
        SCOREBOARD_BOTTOM - SCOREBOARD_TOP,
        SCOREBOARD_CORNER_RADIUS,
        SCOREBOARD_BACKGROUND,
    );

    let title = format!("CLASSEMENT — MANCHE {}", game.scoreboard_round.unwrap_or(1));
    let title_dims = measure_text(&title, Some(font), SCOREBOARD_TITLE_FONT_SIZE, 1.0);
    draw_text_with_outline(
        &title,
        (screen_width() - title_dims.width) / 2.0,
        SCOREBOARD_TOP + SCOREBOARD_TITLE_OFFSET,
        font,
        SCOREBOARD_TITLE_FONT_SIZE,
        ORANGE,
    );

    for (line, (name, points)) in lines.iter().enumerate() {
        let y =
            SCOREBOARD_TOP + SCOREBOARD_FIRST_LINE_OFFSET + line as f32 * SCOREBOARD_LINE_HEIGHT;
        draw_text_with_outline(
            name,
            x + SCOREBOARD_PADDING,
            y,
            font,
            SCOREBOARD_FONT_SIZE,
            WHITE,
        );

        let points_dims = measure_text(points, Some(font), SCOREBOARD_FONT_SIZE, 1.0);
        draw_text_with_outline(
            points,
            x + width - SCOREBOARD_PADDING - points_dims.width,
            y,
            font,
            SCOREBOARD_FONT_SIZE,
            WHITE,
        );
    }
}

/// Largeur du texte le plus large, pour dimensionner une colonne du classement
fn widest_text<'a>(texts: impl Iterator<Item = &'a String>, font: &macroquad::text::Font) -> f32 {
    texts
        .map(|text| measure_text(text, Some(font), SCOREBOARD_FONT_SIZE, 1.0).width)
        .fold(0.0, f32::max)
}
/// Dessine un rectangle aux coins arrondis
fn draw_rounded_filled_rectangle(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    radius: f32,
    color: Color,
) {
    let width = width.max(2.0 * radius);
    let height = height.max(2.0 * radius);

    let corners = [
        (x + radius, y + radius),
        (x + width - radius, y + radius),
        (x + width - radius, y + height - radius),
        (x + radius, y + height - radius),
    ];

    for (x, y) in corners {
        draw_circle(x, y, radius, color);
    }

    draw_rectangle(x, y + radius, width, height - 2.0 * radius, color);
    draw_rectangle(x + radius, y, width - 2.0 * radius, height, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_morceaux_forment_la_phrase_complete() {
        // On forme la chaine au complet
        assert_eq!(PROMPT_SEGMENTS.concat(), PROMPT_TEXT);
        // On verifie que le morceau du milieu est bel et bien ENTER
        assert_eq!(PROMPT_SEGMENTS[1], "ENTER");
    }
    /// A9 : la présentation est invisible au début et complètement visible au milieu
    #[test]
    fn a9_fondu_de_la_presentation() {
        assert_eq!(presentation_alpha(0.0), 0.0);
        assert_eq!(presentation_alpha(PRESENTATION_SECONDS / 2.0), 1.0);
    }
}
