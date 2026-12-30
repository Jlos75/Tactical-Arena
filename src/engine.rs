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
            pass_streak: [0; 2],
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
        unit.alive() && unit.team == self.turn && self.last[unit.team.index()] != Some(unit.id)
    }

    // Exercice 2 : BFS borné ; les unités vivantes et obstacles bloquent le chemin.
    pub fn reachable(&self, unit: &Unit) -> Vec<Pos> {
        if !unit.alive() || !unit.pos.valid() {
            return Vec::new();
        }

        let max_steps = unit.stats.movement;
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut result = Vec::new();

        visited.insert(unit.pos);
        queue.push_back((unit.pos, 0u8));

        while let Some((pos, dist)) = queue.pop_front() {
            if dist >= max_steps {
                continue;
            }

            for next in pos.neighbors() {
                if !self.free(next) {
                    continue;
                }

                // En diagonale, les deux cases latérales doivent aussi être libres.
                if next.x != pos.x && next.y != pos.y {
                    let side_a = Pos::new(next.x, pos.y);
                    let side_b = Pos::new(pos.x, next.y);
                    if !self.free(side_a) || !self.free(side_b) {
                        continue;
                    }
                }

                if visited.insert(next) {
                    result.push(next);
                    queue.push_back((next, dist + 1));
                }
            }
        }

        result
    }

    /// Assaut : portée Chebyshev 2, bloqué par les rochers sur le segment.
    pub fn charge_clear(&self, from: Pos, target: Pos) -> bool {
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
        if !u.alive() || !pos.valid() {
            return Vec::new();
        }

        let mut effects = Vec::new();

        // Garde disponible pour le soldat tant que la capacité n'est pas consommée.
        if u.kind == Kind::Soldier && !u.special_used {
            effects.push(Effect::Guard);
        }

        let range = u16::from(u.stats.range);
        for target in self.units.iter().filter(|e| e.alive() && e.team != u.team) {
            let dist = pos.distance(target.pos);

            // Attaque normale : ignore les obstacles.
            if dist <= range {
                effects.push(Effect::Attack { target: target.id });
            }

            // Capacités offensives spéciales.
            if !u.special_used {
                match u.kind {
                    Kind::Archer if dist <= range => {
                        effects.push(Effect::Volley { target: target.id });
                    }
                    Kind::Cavalry if dist <= 2 && self.charge_clear(pos, target.pos) => {
                        effects.push(Effect::Charge { target: target.id });
                    }
                    _ => {}
                }
            }
        }

        effects
    }

    pub fn legal_actions(&self) -> Vec<Action> {
        if self.outcome != Outcome::Playing {
            return Vec::new();
        }

        let mut actions = Vec::new();

        for unit in self.units.iter().filter(|u| self.eligible(u)) {
            // Effets sans déplacement (effects_at ne génère jamais Wait).
            for effect in self.effects_at(unit, unit.pos) {
                actions.push(Action::Activate {
                    unit: unit.id,
                    to: None,
                    effect,
                });
            }

            // Déplacements seuls, puis déplacements suivis d'un effet depuis la destination.
            for pos in self.reachable(unit) {
                actions.push(Action::Activate {
                    unit: unit.id,
                    to: Some(pos),
                    effect: Effect::Wait,
                });

                for effect in self.effects_at(unit, pos) {
                    actions.push(Action::Activate {
                        unit: unit.id,
                        to: Some(pos),
                        effect,
                    });
                }
            }
        }

        actions.push(Action::Pass);
        actions
    }

    pub fn winner(&self) -> Option<Team> {
        //  Exercice 3 : convertir Outcome en Option.
        match self.outcome {
            Outcome::Won(team) => Some(team),
            Outcome::Draw => None,
            Outcome::Playing => None,
        }
    }

    pub fn apply_action(&mut self, action: Action) -> Result<(), GameError> {
        //  Exercice 3 : validation atomique avant mutation.
        //Verifation partie en cours
        if self.outcome != Outcome::Playing {
            return Err(GameError::Finished);
        }
        if !self.legal_actions().contains(&action) {
            return Err(GameError::IllegalAction);
        }

        self.apply_legal(action, true);
        Ok(())
    }

    // Exercice 3 : une seule transition de tour. record=false évite le coût du journal dans l'IA.
    pub(crate) fn apply_legal(&mut self, action: Action, record: bool) {
        // Exercice 3 : mouvement puis effet, repos, victoire/nul, tour.
        // Ne pas produire de journal quand record=false (simulation IA).
        // Déplacement et application de l'effet
        match action {
            Action::Pass => {}

            Action::Activate { unit, to, effect } => {
                // Récupérer l'indice de l'unité
                let index = self
                    .units
                    .iter()
                    .position(|u| u.id == unit && u.alive())
                    .expect("Unité introuvable");

                // Déplacer l'unité si nécessaire
                if let Some(pos) = to {
                    self.units[index].pos = pos;
                }

                // Appliquer l'effet
                match effect {
                    Effect::Wait => {}

                    Effect::Guard => {
                        self.units[index].shield = true;
                        self.units[index].special_used = true;
                    }

                    Effect::Attack { target }
                    | Effect::Volley { target }
                    | Effect::Charge { target } => {
                        let mut damage = self.units[index].stats.attack;

                        // Bonus capacité offensive
                        if matches!(effect, Effect::Volley { .. } | Effect::Charge { .. }) {
                            damage += 1;
                            self.units[index].special_used = true;
                        }

                        // Recuperer la cible par référence mutable
                        let enemy = self
                            .units
                            .iter_mut()
                            .find(|u| u.id == target && u.alive())
                            .expect("Cible introuvable");

                        // Appliquer garde
                        if enemy.shield {
                            damage = damage.saturating_sub(1);
                            enemy.shield = false;
                        }

                        // Retirer points de vie
                        enemy.hp = enemy.hp.saturating_sub(damage);
                    }
                }
            }
        }

        // Mettre à jour la dernière unité activée
        self.last[self.turn.index()] = action.unit();

        // Compter les passages aussi pendant les simulations de l'IA.
        // Le tour adverse n'interrompt pas la série du camp courant.
        let index = self.turn.index();
        if action == Action::Pass {
            self.pass_streak[index] = self.pass_streak[index].saturating_add(1);
        } else {
            self.pass_streak[index] = 0;
        }

        // Incrémenter le compteur de tours
        self.ply += 1;

        // Vérifier la victoire
        if !self
            .units
            .iter()
            .any(|u| u.team == self.turn.other() && u.alive())
        {
            self.outcome = Outcome::Won(self.turn);
        } else if self.ply >= MAX_TURNS {
            self.outcome = Outcome::Draw;
        }

        // Journaliser uniquement les coups réels
        if record {
            self.log
                .push(format!("{} : {:?}", self.turn.label(), action));
        }

        // Changer le camp courant
        self.turn = self.turn.other();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_game() -> Game {
        let mut g = Game::new(
            42,
            [People::Romans, People::Carthaginians],
            [Controller::Human; 2],
        );
        g.tiles = [[Tile::Grass; SIZE]; SIZE];
        for u in &mut g.units {
            u.pos = Pos::new(if u.team == Team::Blue { 1 } else { 6 }, u.id % 6 + 1);
        }
        g
    }

    #[test]
    fn effects_at_respects_range_and_enemy_only() {
        let mut g = empty_game();
        g.units[0].pos = Pos::new(3, 3); // Soldat bleu (portée 1)
        g.units[1].pos = Pos::new(4, 3); // Allié voisin
        g.units[6].pos = Pos::new(4, 4); // Ennemi en diagonale (Chebyshev = 1)
        g.units[7].pos = Pos::new(5, 5); // Ennemi hors portée (Chebyshev = 2)

        let effects = g.effects_at(&g.units[0], g.units[0].pos);
        assert!(effects.contains(&Effect::Guard));
        assert!(effects.contains(&Effect::Attack { target: 6 }));
        assert!(!effects.contains(&Effect::Attack { target: 1 }));
        assert!(!effects.contains(&Effect::Attack { target: 7 }));
    }

    #[test]
    fn effects_at_hides_used_special_and_handles_obstacles() {
        let mut g = empty_game();
        // Archer bleu (id 2) face à un ennemi derrière un rocher
        g.units[2].pos = Pos::new(1, 3);
        g.units[8].pos = Pos::new(4, 3); // Distance 3 = portée de base
        g.tiles[3][2] = Tile::Rock;

        let e_archer = g.effects_at(&g.units[2], g.units[2].pos);
        assert!(e_archer.contains(&Effect::Attack { target: 8 }));
        assert!(e_archer.contains(&Effect::Volley { target: 8 }));

        g.units[2].special_used = true;
        let e_archer_used = g.effects_at(&g.units[2], g.units[2].pos);
        assert!(e_archer_used.contains(&Effect::Attack { target: 8 }));
        assert!(!e_archer_used.contains(&Effect::Volley { target: 8 }));

        // Cavalier bleu (id 4) : l'assaut est bloqué par un rocher
        g.units[4].pos = Pos::new(3, 3);
        g.units[6].pos = Pos::new(5, 3);
        g.tiles[3][4] = Tile::Rock;

        let e_cav = g.effects_at(&g.units[4], g.units[4].pos);
        assert!(!e_cav.contains(&Effect::Charge { target: 6 }));
        assert!(!e_cav.contains(&Effect::Attack { target: 6 }));

        // Position finale d'un déplacement (3, 2) -> (3, 3) : vérifie depuis la nouvelle case
        g.tiles[3][4] = Tile::Grass;
        g.units[4].pos = Pos::new(3, 2);
        let e_cav_moved = g.effects_at(&g.units[4], Pos::new(3, 3));
        assert!(e_cav_moved.contains(&Effect::Charge { target: 6 }));
        assert_eq!(g.units[4].pos, Pos::new(3, 2)); // aucune mutation
    }

    #[test]
    fn legal_actions_empty_when_finished() {
        let mut g = empty_game();
        g.outcome = Outcome::Won(Team::Blue);
        assert!(g.legal_actions().is_empty());

        g.outcome = Outcome::Draw;
        assert!(g.legal_actions().is_empty());
    }

    #[test]
    fn legal_actions_composite_rules_and_no_duplicates() {
        let mut g = empty_game();
        g.units[0].pos = Pos::new(2, 1); // Soldat bleu éligible
        g.units[6].pos = Pos::new(4, 1); // Ennemi à distance 2
        g.last[0] = Some(1); // Autre soldat bleu en repos

        let before = g.clone();
        let actions = g.legal_actions();

        assert_eq!(g, before);
        assert_eq!(actions.iter().filter(|&&a| a == Action::Pass).count(), 1);
        assert!(!actions.iter().any(|a| a.unit() == Some(1)));
        assert!(!actions.iter().any(|a| matches!(
            a,
            Action::Activate {
                to: None,
                effect: Effect::Wait,
                ..
            }
        )));
        assert!(!actions.contains(&Action::Activate {
            unit: 0,
            to: None,
            effect: Effect::Attack { target: 6 },
        }));
        assert!(actions.contains(&Action::Activate {
            unit: 0,
            to: Some(Pos::new(3, 1)),
            effect: Effect::Attack { target: 6 },
        }));
        assert!(actions.contains(&Action::Activate {
            unit: 0,
            to: Some(Pos::new(3, 1)),
            effect: Effect::Wait,
        }));

        for (i, a) in actions.iter().enumerate() {
            assert!(!actions[i + 1..].contains(a), "Action dupliquée : {a:?}");
        }
    }

    #[test]
    fn invalid_composite_with_used_special() {
        let mut g = empty_game();

        g.units[8].pos = Pos::new(4, 3);
        g.units[2].special_used = true;

        let destination = Pos::new(2, 3);

        // Vérifier que le déplacement est possible
        assert!(g.reachable(&g.units[2]).contains(&destination));

        let action = Action::Activate {
            unit: 2,
            to: Some(destination),
            effect: Effect::Volley { target: 8 },
        };

        let before = g.clone();

        assert_eq!(g.apply_action(action), Err(GameError::IllegalAction));

        // Aucune modification du jeu
        assert_eq!(g, before);
    }

    #[test]
    fn consecutive_passes_are_independent_and_reset_on_activation() {
        let mut g = empty_game();
        assert_eq!(g.pass_streak, [0; 2]);

        for streak in 1..=5 {
            // Une simulation doit modifier la série de sa copie uniquement.
            let simulated = g.simulated(Action::Pass);
            assert_eq!(simulated.pass_streak, [streak, streak - 1]);
            assert_eq!(g.pass_streak, [streak - 1; 2]);

            g.apply_action(Action::Pass).unwrap();
            let mut real_without_log = g.clone();
            real_without_log.log.clear();
            assert_eq!(simulated, real_without_log);

            g.apply_action(Action::Pass).unwrap();
            assert_eq!(g.pass_streak, [streak; 2]);
        }

        let activation = g
            .legal_actions()
            .into_iter()
            .find(|&action| action != Action::Pass)
            .unwrap();
        g.apply_action(activation).unwrap();
        assert_eq!(g.pass_streak, [0, 5]);
    }

    #[test]
    fn simulation_without_log() {
        let g = empty_game();
        let before = g.clone();

        let action = Action::Activate {
            unit: 0,
            to: Some(Pos::new(2, 1)),
            effect: Effect::Guard,
        };

        assert!(g.legal_actions().contains(&action));

        let simulated = g.simulated(action);

        assert_eq!(g, before);
        assert!(simulated.log.is_empty());
        assert_eq!(simulated.ply, g.ply + 1);
        assert_eq!(simulated.turn, Team::Red);

        // Comparer la simulation avec un vrai coup
        let mut real = g.clone();
        real.apply_action(action).unwrap();

        assert_eq!(real.log.len(), g.log.len() + 1);

        real.log.clear();
        assert_eq!(real, simulated);
    }
}
