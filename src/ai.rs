//! Alpha-bêta sur des tours complets. Rayon seulement à la racine.
use crate::model::*;
use rayon::prelude::*;

const WIN_SCORE: i32 = 100_000;

/// Signature commune des heuristiques, utilisées par la même recherche.
pub type EvaluationFn = fn(&Game, Team) -> i32;

// À choisir après la comparaison expérimentale. La référence reste matérielle.
const DEFAULT_EVALUATION: EvaluationFn = evaluate;

pub trait Strategy: Send {
    fn analyze(&mut self, game: &Game) -> SearchReport;
    fn choose_action(&mut self, game: &Game) -> Option<Action> {
        self.analyze(game).action
    }
}
pub struct SequentialStrategy {
    pub depth: u8,
}
pub struct ParallelStrategy {
    pub depth: u8,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchReport {
    pub action: Option<Action>,
    pub completed_depth: u8,
}

/// Score toujours exprimé du point de vue du camp racine.
pub fn evaluate(game: &Game, root: Team) -> i32 {
    // Exercice 4 : concevoir VOTRE fonction d’évaluation de la grille,
    // score relatif à root, états terminaux prioritaires ; justifier et tester les critères.

    // Évaluation des états terminaux
    match game.outcome {
        Outcome::Won(team) => {
            if team == root {
                return WIN_SCORE;
            } else {
                return -WIN_SCORE;
            }
        }
        Outcome::Draw => return 0,
        Outcome::Playing => {}
    }

    let mut score = 0;
    let mut position_score = 0;

    for unit in &game.units {
        let death = if !unit.alive() { 3 } else { 0 };

        let hp_lost = i32::from(unit.stats.hp.saturating_sub(unit.hp));

        let capacity = if unit.alive() && !unit.special_used {
            1
        } else {
            0
        };

        let sign = if unit.team == root { 1 } else { -1 };

        score += sign * (capacity - death - hp_lost);

        if unit.alive() {
            let x = i32::from(unit.pos.x);
            let y = i32::from(unit.pos.y);

            let dx = (x - 3).abs().min((x - 4).abs());
            let dy = (y - 3).abs().min((y - 4).abs());

            let center_bonus = 6 - dx - dy;

            position_score += sign * center_bonus;
        }
    }

    // Malus en cas de pass pour rendre le jeu dynamic malgres la possibilité de mauvais choix
    for team in [Team::Blue, Team::Red] {
        let streak = game.pass_streak[team.index()];

        let penalty = if streak > 0 {
            1 + i32::from(streak.saturating_sub(3))
        } else {
            0
        };

        if team == root {
            score -= penalty;
        } else {
            score += penalty;
        }
    }
    score * 100 + position_score
}

/// Valeur matérielle de présence d'une unité vivante selon son type.
fn unit_base_value(kind: Kind) -> i32 {
    match kind {
        Kind::Soldier => 200,
        Kind::Archer => 220,
        Kind::Cavalry => 260,
    }
}

/// Dégâts effectifs d'un effet offensif compte tenu d'une garde éventuelle.
fn effective_damage(attacker: &Unit, target: &Unit, effect: Effect) -> u8 {
    let mut dmg = attacker.stats.attack;
    if matches!(effect, Effect::Volley { .. } | Effect::Charge { .. }) {
        dmg += 1;
    }
    if target.shield {
        dmg = dmg.saturating_sub(1);
    }
    dmg
}

/// Meilleure menace offensive d'une unité depuis sa case actuelle ou après déplacement.
/// Prendre le maximum évite de compter plusieurs fois la même cible/capacité.
fn best_threat_score(game: &Game, attacker: &Unit) -> i32 {
    let mut best = 0;
    let positions = std::iter::once(attacker.pos).chain(game.reachable(attacker));

    for pos in positions {
        for effect in game.effects_at(attacker, pos) {
            let Some(target_id) = effect.target() else {
                continue;
            };
            let Some(target) = game.unit(target_id) else {
                continue;
            };

            let dmg = effective_damage(attacker, target, effect);
            let value = if dmg >= target.hp {
                90
            } else {
                i32::from(dmg) * 15
            };
            best = best.max(value);
        }
    }

    best
}

/// Deuxième heuristique (tactique) : matériel, capacités/garde, mobilité,
/// repos, position de l'archer et menaces après déplacement.
/// Déterministe, symétrique et sans mutation de l'état.
pub fn evaluate_tactical(game: &Game, root: Team) -> i32 {
    match game.outcome {
        Outcome::Won(team) => {
            return if team == root { WIN_SCORE } else { -WIN_SCORE };
        }
        Outcome::Draw => return 0,
        Outcome::Playing => {}
    }

    let mut score = 0;

    for unit in game.units.iter().filter(|u| u.alive()) {
        // 1. Matériel vivant (présence + PV restants)
        let mut value = unit_base_value(unit.kind) + i32::from(unit.hp) * 60;

        // 2. Garde active ou capacité spéciale encore disponible (pas de double comptage)
        if unit.shield {
            value += 40;
        } else if !unit.special_used {
            value += 35;
        }

        // 3. Mobilité (via BFS borné)
        let mobility_weight = if unit.kind == Kind::Cavalry { 5 } else { 4 };
        value += game.reachable(unit).len() as i32 * mobility_weight;

        // 4. Malus de repos temporaire
        if game.last[unit.team.index()] == Some(unit.id) {
            value -= 20;
        }

        // 5. Positionnement de l'archer (sécurité vs portée optimale)
        if unit.kind == Kind::Archer {
            if let Some(min_dist) = game
                .units
                .iter()
                .filter(|e| e.alive() && e.team != unit.team)
                .map(|e| unit.pos.distance(e.pos))
                .min()
            {
                if min_dist <= 1 {
                    value -= 45;
                } else if min_dist <= u16::from(unit.stats.range) {
                    value += 25;
                }
            }
        }

        // 6. Menace offensive maximale (incluant après déplacement)
        value += best_threat_score(game, unit);

        if unit.team == root {
            score += value;
        } else {
            score -= value;
        }
    }

    score
}

/// Ordre de recherche : éliminations, attaques, rapprochement, garde, passage.
/// Aucun coup légal n'est supprimé : l'ordre ne modifie pas le résultat exact.
fn ordered_actions(game: &Game) -> Vec<Action> {
    // TODO Exercice 4 : optionnel, ordre tactique sans supprimer de coup.
    game.legal_actions()
}
/// Alpha-bêta de référence, avec l'évaluation matérielle.
pub fn alpha_beta(game: &Game, depth: u8, root: Team, alpha: i32, beta: i32) -> i32 {
    alpha_beta_with_eval(game, depth, root, alpha, beta, evaluate)
}

fn alpha_beta_with_eval(
    game: &Game,
    depth: u8,
    root: Team,
    mut alpha: i32,
    mut beta: i32,
    evaluation: EvaluationFn,
) -> i32 {
    if depth == 0 || game.outcome != Outcome::Playing {
        return evaluation(game, root);
    }

    let maximizing = game.turn == root;
    let mut best = if maximizing { i32::MIN } else { i32::MAX };

    for action in ordered_actions(game) {
        let next = game.simulated(action);
        let score = alpha_beta_with_eval(&next, depth - 1, root, alpha, beta, evaluation);

        if maximizing {
            best = best.max(score);
            alpha = alpha.max(best);
        } else {
            best = best.min(score);
            beta = beta.min(best);
        }

        if alpha >= beta {
            break;
        }
    }

    best
}

/// Score d'une action avec l'évaluation matérielle de référence.
pub fn score_action(game: &Game, action: Action, depth: u8) -> i32 {
    score_action_with_eval(game, action, depth, evaluate)
}

fn score_action_with_eval(game: &Game, action: Action, depth: u8, evaluation: EvaluationFn) -> i32 {
    if depth == 0 {
        return evaluation(game, game.turn);
    }

    let next = game.simulated(action);

    alpha_beta_with_eval(&next, depth - 1, game.turn, i32::MIN, i32::MAX, evaluation)
}
fn select(actions: Vec<Action>, scores: Vec<i32>) -> Option<Action> {
    // Exercice 4 : départage déterministe par dernier maximum.
    let mut best_action = None;
    let mut best_score = i32::MIN;

    for (action, score) in actions.into_iter().zip(scores) {
        if score >= best_score {
            best_score = score;
            best_action = Some(action);
        }
    }

    best_action
}
/// Exercice 4 : évaluer toutes les branches racine à depth, sans limite de nœuds.
/// Même résultat exact dans les deux modes, départage déterministe.
pub fn search_report(game: &Game, depth: u8, parallel: bool) -> SearchReport {
    search_report_with_eval(game, depth, parallel, DEFAULT_EVALUATION)
}

/// Même recherche exacte et même ordre des actions pour les deux heuristiques.
pub fn search_report_with_eval(
    game: &Game,
    depth: u8,
    parallel: bool,
    evaluation: EvaluationFn,
) -> SearchReport {
    let actions = game.legal_actions();

    if actions.is_empty() || depth == 0 {
        return SearchReport {
            action: None,
            completed_depth: 0,
        };
    }

    let scores: Vec<i32> = if parallel {
        actions
            .par_iter()
            .map(|&action| score_action_with_eval(game, action, depth, evaluation))
            .collect()
    } else {
        actions
            .iter()
            .map(|&action| score_action_with_eval(game, action, depth, evaluation))
            .collect()
    };

    SearchReport {
        action: select(actions, scores),
        completed_depth: depth,
    }
}
impl Strategy for SequentialStrategy {
    fn analyze(&mut self, game: &Game) -> SearchReport {
        search_report(game, self.depth, false)
    }
}
impl Strategy for ParallelStrategy {
    fn analyze(&mut self, game: &Game) -> SearchReport {
        search_report(game, self.depth, true)
    }
}
pub fn decide<S: Strategy + ?Sized>(strategy: &mut S, game: &Game) -> Option<Action> {
    // Exercice 4 : appel via borne de trait.
    strategy.choose_action(game)
}
pub fn strategy(game: &Game) -> Option<Box<dyn Strategy>> {
    // Exercice 4 : sélectionner le contrôleur du camp courant, son mode et sa profondeur.
    match game.controllers[game.turn.index()] {
        Controller::Human => None,

        Controller::Ai {
            difficulty,
            parallel,
        } => {
            let depth = difficulty.depth();

            if parallel {
                Some(Box::new(ParallelStrategy { depth }))
            } else {
                Some(Box::new(SequentialStrategy { depth }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear_game() -> Game {
        let mut g = Game::new(42, [People::Romans, People::Romans], [Controller::Human; 2]);
        g.tiles = [[Tile::Grass; SIZE]; SIZE];
        for u in &mut g.units {
            u.hp = 0; // On ne place que les unités nécessaires à chaque scénario.
        }
        g
    }

    fn place(g: &mut Game, id: u8, pos: Pos, hp: u8) {
        let u = &mut g.units[id as usize];
        u.pos = pos;
        u.hp = hp;
        u.special_used = false;
        u.shield = false;
    }

    #[test]
    fn tactical_eval_symmetry_determinism_and_terminal() {
        let mut g = clear_game();
        place(&mut g, 0, Pos::new(2, 2), 3);
        place(&mut g, 2, Pos::new(0, 2), 1);
        place(&mut g, 6, Pos::new(5, 5), 3);
        place(&mut g, 8, Pos::new(7, 5), 1);

        let before = g.clone();
        let s_blue = evaluate_tactical(&g, Team::Blue);
        let s_red = evaluate_tactical(&g, Team::Red);

        assert_eq!(g, before); // aucune mutation
        assert_eq!(s_blue, -s_red); // symétrie exacte
        assert_eq!(s_blue, evaluate_tactical(&g, Team::Blue)); // déterminisme

        g.outcome = Outcome::Won(Team::Blue);
        assert_eq!(evaluate_tactical(&g, Team::Blue), WIN_SCORE);
        assert_eq!(evaluate_tactical(&g, Team::Red), -WIN_SCORE);

        g.outcome = Outcome::Draw;
        assert_eq!(evaluate_tactical(&g, Team::Blue), 0);
    }

    #[test]
    fn threatened_unit_and_possible_elimination() {
        // Scénario 1 : Soldat bleu menacé après déplacement par un soldat rouge.
        let mut safe = clear_game();
        place(&mut safe, 0, Pos::new(1, 1), 2);
        place(&mut safe, 6, Pos::new(6, 6), 4);

        let mut threatened = safe.clone();
        place(&mut threatened, 6, Pos::new(3, 1), 4); // Peut se déplacer en (2,1) et éliminer u0 (2 PV)

        assert!(evaluate_tactical(&threatened, Team::Blue) < evaluate_tactical(&safe, Team::Blue));
        // L'évaluation matérielle ne voit pas la menace : seuls les 2 points de
        // position (center_bonus du soldat rouge passant de 2 à 4) changent.
        assert_eq!(
            evaluate(&threatened, Team::Blue) - evaluate(&safe, Team::Blue),
            -2
        );

        // Scénario 2 : Élimination possible par l'archer bleu (Volée sur un ennemi à 2 PV).
        let mut no_kill = clear_game();
        place(&mut no_kill, 2, Pos::new(1, 3), 1);
        place(&mut no_kill, 6, Pos::new(4, 3), 3); // Hors portée de kill immédiat

        let mut can_kill = no_kill.clone();
        can_kill.units[6].hp = 2; // Volée = 2 dégâts -> élimination possible

        assert!(
            evaluate_tactical(&can_kill, Team::Blue) - evaluate_tactical(&no_kill, Team::Blue)
                > evaluate(&can_kill, Team::Blue) - evaluate(&no_kill, Team::Blue)
        );
    }

    #[test]
    fn archer_to_protect() {
        // Archer bleu à portée optimale vs archer bleu exposé au corps-à-corps.
        let mut protected = clear_game();
        place(&mut protected, 2, Pos::new(1, 3), 1);
        place(&mut protected, 6, Pos::new(4, 3), 4); // Distance 3 (optimale)

        let mut exposed = protected.clone();
        place(&mut exposed, 6, Pos::new(2, 3), 4); // Distance 1 (archer exposé)

        assert!(
            evaluate_tactical(&protected, Team::Blue) > evaluate_tactical(&exposed, Team::Blue)
        );
    }

    #[test]
    fn blocked_cavalry_has_lower_score() {
        let mut mobile = clear_game();
        place(&mut mobile, 4, Pos::new(3, 3), 2);
        place(&mut mobile, 6, Pos::new(7, 7), 4);

        let mut blocked = mobile.clone();
        for p in [
            Pos::new(2, 3),
            Pos::new(4, 3),
            Pos::new(3, 2),
            Pos::new(3, 4),
            Pos::new(2, 2),
            Pos::new(4, 2),
            Pos::new(2, 4),
            Pos::new(4, 4),
        ] {
            blocked.tiles[p.y as usize][p.x as usize] = Tile::Rock;
        }

        assert!(evaluate_tactical(&mobile, Team::Blue) > evaluate_tactical(&blocked, Team::Blue));
        assert_eq!(
            evaluate(&mobile, Team::Blue),
            evaluate(&blocked, Team::Blue)
        );
    }
}
