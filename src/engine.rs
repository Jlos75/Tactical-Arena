use crate::model::*;
use rand::{rngs::StdRng, seq::SliceRandom, SeedableRng};
use std::collections::{HashSet, VecDeque};

// Exercice 1 : la carte est reproductible et le terrain praticable est connexe.
pub fn connected(tiles: &[[Tile; SIZE]; SIZE]) -> bool {
    let mut passable_count = 0;
    let mut start = None;

    for (y, row) in tiles.iter().enumerate() {
        for (x, tile) in row.iter().enumerate() {
            if tile.passable() {
                passable_count += 1;
                if start.is_none() {
                    start = Some(Pos::new(x as u8, y as u8));
                }
            }
        }
    }

    let Some(first) = start else {
        return false;
    };

    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    visited.insert(first);
    queue.push_back(first);

    while let Some(pos) = queue.pop_front() {
        let x = pos.x as i16;
        let y = pos.y as i16;

        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if nx >= 0 && ny >= 0 && nx < SIZE as i16 && ny < SIZE as i16 {
                let next = Pos::new(nx as u8, ny as u8);
                if tiles[next.y as usize][next.x as usize].passable() && visited.insert(next) {
                    queue.push_back(next);
                }
            }
        }
    }

    visited.len() == passable_count
}

pub fn generate_map(seed: u32) -> [[Tile; SIZE]; SIZE] {
    let mut rng = StdRng::seed_from_u64(u64::from(seed));
    let mut positions: Vec<Pos> = (0..SIZE as u8)
        .flat_map(|y| (0..SIZE as u8).map(move |x| Pos::new(x, y)))
        .collect();

    loop {
        positions.shuffle(&mut rng);
        let mut tiles = [[Tile::Grass; SIZE]; SIZE];

        for &pos in &positions[0..4] {
            tiles[pos.y as usize][pos.x as usize] = Tile::Rock;
        }
        for &pos in &positions[4..8] {
            tiles[pos.y as usize][pos.x as usize] = Tile::Forest;
        }

        if connected(&tiles) {
            return tiles;
        }
    }
}

impl Game {
    pub fn new(seed: u32, peoples: [People; 2], controllers: [Controller; 2]) -> Self {
        let tiles = generate_map(seed);
        let mut units = Vec::new();
        let mut spawn_rng = StdRng::seed_from_u64(u64::from(seed) ^ 0xA7E9_513C_6B82_D40F);
        let mut positions: Vec<_> = (0..SIZE as u8)
            .flat_map(|y| (0..SIZE as u8).map(move |x| Pos::new(x, y)))
            .filter(|p| tiles[p.y as usize][p.x as usize].passable())
            .collect();
        positions.shuffle(&mut spawn_rng);
        for team in [Team::Blue, Team::Red] {
            for (i, &kind) in Kind::ALL.iter().enumerate() {
                let stats = peoples[team.index()].stats(kind);
                for copy in 0..2 {
                    let id = (team.index() * 6 + 2 * i + copy) as u8;
                    units.push(Unit {
                        id,
                        team,
                        kind,
                        pos: positions[units.len()],
                        stats,
                        hp: stats.hp,
                        special_used: false,
                        shield: false,
                    });
                }
            }
        }
        Self {
            seed,
            peoples,
            controllers,
            tiles,
            units,
            turn: Team::Blue,
            last: [None; 2],
            ply: 0,
            outcome: Outcome::Playing,
            log: vec!["La bataille commence. Aux Bleus de jouer.".into()],
        }
    }

    pub fn unit(&self, id: u8) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id && u.alive())
    }

    pub fn occupant(&self, p: Pos) -> Option<&Unit> {
        self.units.iter().find(|u| u.alive() && u.pos == p)
    }

    pub fn free(&self, p: Pos) -> bool {
        p.valid() && self.tiles[p.y as usize][p.x as usize].passable() && self.occupant(p).is_none()
    }

    pub fn eligible(&self, unit: &Unit) -> bool {
        // TODO Exercice 2 : appartenance, vie et repos.
        unit.alive() && unit.team == self.turn && self.last[unit.team.index()] != Some(unit.id)
    }

    // Exercice 2 : BFS borné ; les unités vivantes et obstacles bloquent le chemin.
    pub fn reachable(&self, unit: &Unit) -> Vec<Pos> {
        // TODO Exercice 2 : BFS borné à 8 voisins ; contrôler les deux cases latérales en diagonale.
        let _ = unit;
        Vec::new()
    }

    /// Assaut : portée Chebyshev 2, bloqué par les rochers sur le segment.
    pub fn charge_clear(&self, from: Pos, target: Pos) -> bool {
        // TODO Exercice 2 : contrôler les cases intermédiaires, y compris les coins.
        if !from.valid() || !target.valid() {
            return false;
        }
        // Direction du segment
        let dx = i32::from(target.x) - i32::from(from.x);
        let dy = i32::from(target.y) - i32::from(from.y);

        // Rectangle englobant le segment
        let min_x = from.x.min(target.x);
        let max_x = from.x.max(target.x);
        let min_y = from.y.min(target.y);
        let max_y = from.y.max(target.y);

        for x in min_x..=max_x {
            for y in min_y..=max_y {
                // Seuls les rochers bloquent l'assaut
                if self.tiles[y as usize][x as usize] != Tile::Rock {
                    continue;
                }

                // Position du rocher par rapport au départ
                let rx = i32::from(x) - i32::from(from.x);
                let ry = i32::from(y) - i32::from(from.y);

                // Produit vectoriel
                let cross = dx * ry - dy * rx;

                // Intersection du segment avec le rocher
                if 2 * cross.abs() <= dx.abs() + dy.abs() {
                    return false;
                }
            }
        }
    true
    }

    // Exercice 2 : les effets sont vérifiés depuis la destination éventuelle, sans muter le jeu.
    pub fn effects_at(&self, u: &Unit, pos: Pos) -> Vec<Effect> {
        // TODO Exercice 2 : attaques et capacités depuis pos, sans mutation ; utiliser charge_clear.
        let _ = (u, pos);
        Vec::new()
    }

    pub fn legal_actions(&self) -> Vec<Action> {
        // TODO Exercice 2 : combiner destination et effet, plus Pass.
        Vec::new()
    }

    pub fn winner(&self) -> Option<Team> {
        // TODO Exercice 3 : convertir Outcome en Option.
        None
    }

    pub fn apply_action(&mut self, action: Action) -> Result<(), GameError> {
        // TODO Exercice 3 : validation atomique avant mutation.
        let _ = action;
        Err(GameError::Incomplete)
    }

    // Exercice 3 : une seule transition de tour. record=false évite le coût du journal dans l'IA.
    pub(crate) fn apply_legal(&mut self, action: Action, record: bool) {
        // TODO Exercice 3 : mouvement puis effet, repos, victoire/nul, tour.
        // Ne pas produire de journal quand record=false (simulation IA).
        let _ = (action, record);
    }

    /// Simulation sans historique : l'action doit provenir de legal_actions.
    pub(crate) fn simulated(&self, action: Action) -> Self {
        let mut next = Self {
            log: Vec::new(),
            ..self.clone()
        };
        next.apply_legal(action, false);
        next
    }
}
