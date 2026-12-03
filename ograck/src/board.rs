const BOARD_WIDTH: usize = crate::game::WINDOW_WIDTH / crate::game::TILE_SIZE;
const BOARD_HEIGHT: usize = crate::game::WINDOW_HEIGHT / crate::game::TILE_SIZE;

/// Planche de jeu
pub struct Board {
    pub width: usize,
    pub height: usize,
    pub obstacles: [bool; BOARD_WIDTH * BOARD_HEIGHT],
}

impl Board {
    /// Génère une nouvelle planche de jeu
    pub fn new() -> Self {
        let mut obstacles = [false; BOARD_WIDTH * BOARD_HEIGHT];

        let quart_x = BOARD_WIDTH / 4;
        let center_y = BOARD_HEIGHT / 2;

        for x in quart_x..(BOARD_WIDTH - quart_x) {
            obstacles[center_y * BOARD_WIDTH + x] = true;
        }

        let quart_y = BOARD_HEIGHT / 4;
        let center_x = BOARD_WIDTH / 2;

        for y in quart_y..center_y {
            obstacles[y * BOARD_WIDTH + center_x] = true;
        }

        Self {
            width: BOARD_WIDTH,
            height: BOARD_HEIGHT,
            obstacles,
        }
    }

    /// Crée une planche de jeu à partir d'une spécification
    /// 
    /// La spécification est une chaîne de caractères qui indique l'emplacement des obstacles
    pub fn from(obstacles: String) -> Self {
        let mut grid = Self::new();

        for (i, c) in obstacles.chars().enumerate() {
            if i < BOARD_WIDTH * BOARD_HEIGHT {
                grid.obstacles[i] = c == '1';
            } else {
                break; // ignore les caractères supplémentaires
            }
        }

        grid
    }

    /// Vérifie si un emplacement contient un obstacle
    pub fn is_obstacle(&self, x: usize, y: usize) -> Option<bool> {
        if x < self.width && y < self.height {
            Some(self.obstacles[y * self.width + x])
        } else {
            None
        }
    }

    /// Vérifie si un emplacement est libre
    pub fn is_empty_tile(&self, x: usize, y: usize) -> bool {
        self.is_obstacle(x, y) == Some(false)
    }

    /// Trouve un emplacement libre au hasard
    pub fn random_empty_tile(&self) -> Option<(usize, usize)> {
        let available_positions: Vec<usize> = (0..(self.width * self.height))
            .filter(|number| self.is_empty_tile(number % self.width, number / self.width))
            .collect();
        if available_positions.is_empty() {
            return None;
        }

        let position = available_positions[rand::random_range(0..available_positions.len())];

        Some((position % self.width, position / self.width))
    }

    /// Convertit une planche de jeu en chaîne de caractères
    pub fn serialize(&self) -> String {
        self.obstacles
            .iter()
            .map(|&b| if b { '1' } else { '0' })
            .collect()
    }
    //calculer la marge pour le placement des obstacles sur le plateau de jeu
    fn calculate_margin(dimension: usize) -> usize {
        const BORDER_DIVISER_PERCENTAGE: usize = 10;
        let margin = dimension / BORDER_DIVISER_PERCENTAGE;
        if dimension % BORDER_DIVISER_PERCENTAGE == 0 {
            margin
        } else {
            margin + 1
        }
    }

    fn distance_to_closest_player(
        x: usize,
        y: usize,
        placed_players: &[(usize, usize)],
    ) -> Option<i64> {
        let mut minimum_distance = None;

        for &(player_x, player_y) in placed_players {
            let difference_x = x as i64 - player_x as i64;
            let difference_y = y as i64 - player_y as i64;
            let distance = difference_x * difference_x + difference_y * difference_y;
            match minimum_distance {
                None => minimum_distance = Some(distance),

                Some(minimum) if distance < minimum => {
                    minimum_distance = Some(distance);
                }

                _ => {}
            }
        }
        minimum_distance
    }

    pub fn initial_position(&self, placed_players: &[(usize, usize)]) -> Option<(usize, usize)> {
        let margin_x = Self::calculate_margin(self.width);
        let margin_y = Self::calculate_margin(self.height);

        let mut best_position = None;
        let mut best_distance = -1;

        for y in margin_y..self.height - margin_y {
            for x in margin_x..self.width - margin_x {
                if !self.is_empty_tile(x, y) {
                    continue;
                }
                let distance = Self::distance_to_closest_player(x, y, placed_players);

                // le tuile est deja occupe par le joueur
                if distance == Some(0) {
                    continue;
                }

                // si aucon joueur n'est pas place sur le plateau de jeu, on peut placer le joueur a n'importe quel endroit libre
                let distance = distance.unwrap_or(0);

                if distance > best_distance {
                    best_position = Some((x, y));
                    best_distance = distance;
                }
            }
        }
        best_position
    }
}
