const BOARD_WIDTH: usize = crate::game::WINDOW_WIDTH / crate::game::TILE_SIZE;
const BOARD_HEIGHT: usize = crate::game::WINDOW_HEIGHT / crate::game::TILE_SIZE;

const TETROMINOS: [[(usize, usize); 4]; 7] = [
    [(0, 0), (1, 0), (2, 0), (3, 0)], // I
    [(0, 0), (1, 0), (0, 1), (1, 1)], // O
    [(0, 0), (1, 0), (2, 0), (1, 1)], // T
    [(1, 0), (2, 0), (0, 1), (1, 1)], // S
    [(0, 0), (1, 0), (1, 1), (2, 1)], // Z
    [(0, 0), (0, 1), (0, 2), (1, 2)], // L
    [(1, 0), (1, 1), (1, 2), (0, 2)], // J
];
const PIECE_SPACING: usize = 5; // boîte de 4 + 1 tuile de couloir
/// Planche de jeu
pub struct Board {
    pub width: usize,
    pub height: usize,
    pub tuiles: [u8; BOARD_WIDTH * BOARD_HEIGHT],
}

impl Board {
    /// Génère une nouvelle planche de jeu
    pub fn new() -> Self {
        // Commencer avec des pavés : code 5.
        let mut tuiles = [5; BOARD_WIDTH * BOARD_HEIGHT];

        // Choisir un type de sol pour chaque case.
        for tuile in &mut tuiles {
            *tuile = rand::random_range(5..=7);
        }

        // Garantir la présence des trois types de sol.
        tuiles[0] = 5;
        tuiles[1] = 6;
        tuiles[2] = 7;

        let mut numero_bloc = 0;

        for y in (1..BOARD_HEIGHT).step_by(4) {
            for x in (1..BOARD_WIDTH).step_by(4) {
                if numero_bloc < 5 || rand::random_bool(0.50) {
                    let code = if numero_bloc < 5 {
                        // Les cinq premiers groupes utilisent les codes 0 à 4.
                        numero_bloc as u8
                    } else {
                        // Choisir un obstacle parmi les cinq.
                        rand::random_range(0..=4)
                    };

                    //une pièce de Tetris au hasard,
                    let piece = TETROMINOS[rand::random_range(0..TETROMINOS.len())];
                    let rotation = rand::random_range(0..4);
                    let cases = piece.map(|(px, py)| rotate(px, py, rotation));

                    // La pièce doit rester dans le plateau sans toucher les bords
                    let dans_le_plateau = cases
                        .iter()
                        .all(|&(px, py)| x + px < BOARD_WIDTH - 1 && y + py < BOARD_HEIGHT - 1);

                    if dans_le_plateau {
                        for (px, py) in cases {
                            tuiles[(y + py) * BOARD_WIDTH + x + px] = code;
                        }
                    }
                }

                numero_bloc += 1;
            }
        }

        // Retourner le plateau créé.
        Self {
            width: BOARD_WIDTH,
            height: BOARD_HEIGHT,
            tuiles,
        }
    }

    pub fn tuile(&self, x: usize, y: usize) -> Option<u8> {
        if x < self.width && y < self.height {
            let index = y * self.width + x;
            Some(self.tuiles[index])
        } else {
            None
        }
    }

    /// Crée une planche de jeu à partir d'une spécification
    ///
    /// La spécification est une chaîne de caractères qui indique l'emplacement des obstacles
    pub fn from(texte: String) -> Option<Self> {
        let octets = texte.as_bytes();

        //pour que tous le joueur aient la meme carte
        if octets.len() != BOARD_WIDTH * BOARD_HEIGHT {
            return None;
        }
        let mut tuiles = [5; BOARD_WIDTH * BOARD_HEIGHT];
        for (index, caractere) in texte.chars().enumerate() {
            tuiles[index] = match caractere {
                '0' => 0,
                '1' => 1,
                '2' => 2,
                '3' => 3,
                '4' => 4,
                '5' => 5,
                '6' => 6,
                '7' => 7,
                _ => return None,
            };
        }

        Some(Self {
            width: BOARD_WIDTH,
            height: BOARD_HEIGHT,
            tuiles,
        })
    }

    /// Vérifie si un emplacement contient un obstacle
    pub fn is_obstacle(&self, x: usize, y: usize) -> Option<bool> {
        match self.tuile(x, y) {
            Some(code) => {
                if code <= 4 {
                    Some(true)
                } else {
                    Some(false)
                }
            }
            None => None,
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
        let mut texte = String::new();

        for code in &self.tuiles {
            texte.push_str(&code.to_string());
        }

        texte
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

/// Fait tourner une case de pièce
fn rotate(x: usize, y: usize, rotation: usize) -> (usize, usize) {
    let (mut x, mut y) = (x, y);
    for _ in 0..rotation {
        (x, y) = (3 - y, x);
    }
    (x, y)
}
