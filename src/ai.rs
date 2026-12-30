//! Alpha-bêta sur des tours complets. Rayon seulement à la racine.
use crate::model::*;
use rayon::prelude::*;
use std::cmp::Reverse;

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
    //  Exercice 4 : concevoir VOTRE fonction d’évaluation de la grille,
    // score relatif à root, états terminaux prioritaires ; justifier et tester les critères.
    const WIN_SCORE: i32 = 100_000;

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

    for unit in &game.units {
        // Valeur d'une unité éliminée
        let death = if !unit.alive() { 3 } else { 0 };

        // Nombre de PV perdus
        let hp_lost = i32::from(
            unit.stats.hp.saturating_sub(unit.hp)
        );

        if unit.team == root {
            score -= death + hp_lost;
        } else {
            score += death + hp_lost;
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
pub fn alpha_beta(game: &Game, depth: u8, root: Team, mut alpha: i32, mut beta: i32) -> i32 {
    // Exercice 4 : récursion Max/Min, bornes alpha/bêta, coupure.
    // Condition d'arrêt
    if depth == 0 || game.outcome != Outcome::Playing {
        return evaluate(game, root);
    }

    // Récupérer toutes les actions possibles
    let actions = ordered_actions(game);

    if game.turn == root {
        // MAX : notre camp
        let mut best = i32::MIN;

        for action in actions {
            let next = game.simulated(action);

            let score = alpha_beta(
                &next,
                depth - 1,
                root,
                alpha,
                beta,
            );
            best = best.max(score);
            alpha = alpha.max(best);

            if alpha >= beta {
                break;
            }
        }

        best
    } else {
        // MIN : camp adverse
        let mut best = i32::MAX;

        for action in actions {
            let next = game.simulated(action);

            let score = alpha_beta(
                &next,
                depth - 1,
                root,
                alpha,
                beta,
            );

            best = best.min(score);
            beta = beta.min(best);

            if alpha >= beta {
                break;
            }
        }

        best
    }
}

pub fn score_action(game: &Game, action: Action, depth: u8) -> i32 {
    //  Exercice 4 : simuler puis appeler    à profondeur - 1.
    if depth == 0 {
        return evaluate(game, game.turn);
    }

    let next = game.simulated(action);

    alpha_beta(
        &next,
        depth - 1,
        game.turn,
        i32::MIN,
        i32::MAX,
    )
}
fn select(actions: Vec<Action>, scores: Vec<i32>) -> Option<Action> {
    //  Exercice 4 : départage déterministe par dernier maximum.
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
///  Exercice 4 : évaluer toutes les branches racine à depth, sans limite de nœuds.
/// Même résultat exact dans les deux modes, départage déterministe.
pub fn search_report(game: &Game, depth: u8, parallel: bool) -> SearchReport {
let actions = game.legal_actions();

    // Aucune recherche possible
    if actions.is_empty() || depth == 0 {
        return SearchReport {
            action: None,
            completed_depth: 0,
        };
    }

    // Le parallélisme sera implémenté dans l'issue #17
    let _ = parallel;

    // Calcul séquentiel des scores
    let scores: Vec<i32> = actions
        .iter()
        .map(|&action| score_action(game, action, depth))
        .collect();

    // Sélection de la meilleure action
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
        // TODO Exercice 4 : recherche parallèle à la racine
        let _ = game;
        SearchReport {
            action: None,
            completed_depth: 0,
        }
    }
}
pub fn decide<S: Strategy + ?Sized>(strategy: &mut S, game: &Game) -> Option<Action> {
    //  Exercice 4 : appel via borne de trait.
    strategy.choose_action(game)
}
pub fn strategy(game: &Game) -> Option<Box<dyn Strategy>> {
    //  Exercice 4 : sélectionner le contrôleur du camp courant, son mode et sa profondeur.
    match game.controllers[game.turn.index()] {
        Controller::Human => None,

        Controller::Ai { difficulty, parallel } => {
            let depth = difficulty.depth();

            if parallel {
                Some(Box::new(ParallelStrategy { depth }))
            } else {
                Some(Box::new(SequentialStrategy { depth }))
            }
        }
    }
}