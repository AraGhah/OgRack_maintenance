/// Paramètres de la partie choisis par l'hôte (M11)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub zombie_speed: f32,              
    pub human_speed: f32,               
    pub initial_zombie_delay_secs: u64, 
    pub music_volume: f32,              
    pub effects_volume: f32,            
    pub beam_length: f32,               
    pub beam_angle: f32,                
    pub points_to_win: u32,
}

/// Valeurs par défaut M11
impl Default for Settings {
    fn default() -> Self {
        Settings {
            zombie_speed: 6.0,
            human_speed: 10.0,
            initial_zombie_delay_secs: 10,
            music_volume: 1.0,
            effects_volume: 1.0,
            beam_length: 8.0,
            beam_angle: 90.0,
            points_to_win: 500,
        }
    }
}