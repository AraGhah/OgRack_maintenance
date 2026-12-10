use macroquad::audio::{Sound, load_sound, stop_sound};
use macroquad::text::{Font, load_ttf_font};
use macroquad::texture::{Texture2D, load_texture};
/// Ressources (images et sons)
pub struct Assets {
    pub intro_music: Option<Sound>,
    pub game_music: Option<Sound>,
    pub frog_font: Option<Font>,
    pub comic_font: Font,
    pub intro_background: Option<Texture2D>,
    pub host_join_background: Option<Texture2D>,
    pub lobby_background: Option<Texture2D>,
    //pub human: Option<Texture2D>,
    //pub zombie: Option<Texture2D>,
    pub characters: Option<Texture2D>, // M7 : planche avec les 8 directions des personnages
    pub footprint: Option<Texture2D>, // E10 : traces de pas des zombies
    pub tiles: Option<Texture2D>,
    pub human_footsteps_sound: Option<Sound>,
    pub zombie_groaning_sound: Option<Sound>,
    pub disconnected_background: Option<Texture2D>,
    pub end_background: Option<Texture2D>,
    pub end_music: Option<Sound>,
    pub radar_beep: Option<Sound>,
    pub team_logo: Option<Texture2D>,
    pub zombie_walking_sound: Option<Sound>,
}

impl Assets {
    /// Charge les ressources (images et sons) utilisées par le jeu
    pub async fn load() -> Self {
        let intro_music = load_sound("./assets/abydos_music-60s-garage-rock-loop-1-238513.ogg")
            .await
            .unwrap();

        let frog_font = load_ttf_font("./assets/SuperFrog-Yqy1q.ttf").await.unwrap();
        let comic_font = load_ttf_font("./assets/SuperComic-qZg62.ttf")
            .await
            .unwrap();

        let intro_background = load_texture("./assets/runner1.png").await.unwrap();
        let team_logo = load_texture("./assets/team_logo.png").await.unwrap(); // A9
        Self {
            intro_music: Some(intro_music),
            game_music: None,
            zombie_walking_sound: None,
            frog_font: Some(frog_font),
            comic_font,
            intro_background: Some(intro_background),
            host_join_background: None,
            lobby_background: None,
            //human: None,
            //zombie: None,
            characters: None,
            footprint: None,
            tiles: None,
            human_footsteps_sound: None,
            zombie_groaning_sound: None,
            disconnected_background: None,
            end_background: None,
            end_music: None,
            radar_beep: None,
            team_logo: Some(team_logo),
        }
    }

    //charger l'image de debut
    pub async fn load_host_join(&mut self) {
        if self.host_join_background.is_none() {
            let backround = load_texture("./assets/runner2.png").await.unwrap();
            self.host_join_background = Some(backround);
        }
    }
    //Charger l'image de lobby
    pub async fn load_lobby(&mut self) {
        if self.lobby_background.is_none() {
            let background = load_texture("./assets/runner3.png").await.unwrap();
            self.lobby_background = Some(background);
        }
    }

    //Charger la scene de fin
    pub async fn load_end_scene(&mut self, won: bool) {
        let image_path = if won {
            "./assets/victory_screen.png"
        } else {
            "./assets/defeat_screen.png"
        };

        let music_path = if won {
            "./assets/victory_sound_effect.wav"
        } else {
            "./assets/defeat_sound_effect.wav"
        };

        if self.end_background.is_none() {
            self.end_background = Some(load_texture(image_path).await.unwrap());
        }

        if self.end_music.is_none() {
            self.end_music = Some(load_sound(music_path).await.unwrap());
        }
    }

    pub async fn load_disconnected(&mut self) {
        if self.disconnected_background.is_none() {
            let background = load_texture("./assets/lost_connection.png").await.unwrap();

            self.disconnected_background = Some(background);
        }
    }

    //Charge une ressource de partie par appel
    pub async fn load_playing_next(&mut self) -> bool {
        if self.characters.is_none() {
            self.characters = Some(load_texture("./assets/humans_and_zombie.png").await.unwrap());
        } else if self.tiles.is_none() {
            self.tiles = Some(load_texture("./assets/tiles_v2.png").await.unwrap());
        } else if self.human_footsteps_sound.is_none() {
            self.human_footsteps_sound = Some(
                load_sound("./assets/human_footsteps_sound_effect.wav")
                    .await
                    .unwrap(),
            );
        } else if self.zombie_walking_sound.is_none() {
            self.zombie_walking_sound = Some(
                load_sound("./assets/zombie_walking_sound_effect.wav")
                    .await
                    .unwrap(),
            );
        } else if self.zombie_groaning_sound.is_none() {
            self.zombie_groaning_sound = Some(
                load_sound("./assets/zombie_groaning_sound_effect.wav")
                    .await
                    .unwrap(),
            );
        } else if self.game_music.is_none() {
            self.game_music = Some(
                load_sound("./assets/emmraan-rise-of-the-zombies-253760.ogg")
                    .await
                    .unwrap(),
            );
        } else if self.radar_beep.is_none() {
            self.radar_beep = Some(load_sound("./assets/radar_beep.wav").await.unwrap());
        }else if self.footprint.is_none() {
            self.footprint = Some(load_texture("./assets/footprint.png").await.unwrap());
        }

        self.playing_assets_loaded().await
    }
    pub async fn playing_assets_loaded(&self) -> bool {
        let ressources = [
            //self.human.is_some(),
            //self.zombie.is_some(),
            self.characters.is_some(),
            self.footprint.is_some(),
            self.tiles.is_some(),
            self.zombie_walking_sound.is_some(),
            self.human_footsteps_sound.is_some(),
            self.zombie_groaning_sound.is_some(),
            self.game_music.is_some(),
            self.radar_beep.is_some(),
        ];
        for charged_ressources in ressources {
            if !charged_ressources {
                return false;
            }
        }
        true
    }

    //liberer les ressources propres a l'intro
    pub async fn uncharge_intro(&mut self) {
        self.intro_background = None;
        self.frog_font = None;
        self.team_logo = None;
    }

    pub async fn uncharge_host_join(&mut self) {
        self.host_join_background = None;
    }
    pub async fn uncharge_lobby(&mut self) {
        self.lobby_background = None;
    }

    pub async fn uncharge_intro_music(&mut self) {
        match &self.intro_music {
            Some(music) => {
                stop_sound(music);
            }
            None => {}
        }
        self.intro_music = None;
    }
    pub async fn uncharge_playing(&mut self) {
        match &self.game_music {
            Some(music) => {
                stop_sound(music);
            }
            None => {}
        }
        if let Some(sound) = self.zombie_walking_sound.take() {
            stop_sound(&sound);
        }
        self.game_music = None;
        match &self.human_footsteps_sound {
            Some(sound) => {
                stop_sound(sound);
            }
            None => {}
        }
        match &self.zombie_groaning_sound {
            Some(sound) => {
                stop_sound(sound);
            }
            None => {}
        }

        match &self.radar_beep {
            Some(sound) => {
                stop_sound(sound);
            }
            None => {}
        }

        self.radar_beep = None;

        self.human_footsteps_sound = None;
        self.zombie_groaning_sound = None;
        //self.human = None;
        //self.zombie = None;
        self.characters = None;
        self.footprint = None;
        self.tiles = None;
    }

    pub fn uncharge_end_scene(&mut self) {
        if let Some(music) = &self.end_music {
            stop_sound(music);
        }

        self.end_music = None;
        self.end_background = None;
    }
}
