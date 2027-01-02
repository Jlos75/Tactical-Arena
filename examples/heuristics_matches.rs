//! Quatre parties complètes : heuristique matérielle contre heuristique tactique.
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};
use tactical_arena::{
    ai::{evaluate, evaluate_tactical, search_report_with_eval, EvaluationFn},
    model::*,
};

const DEPTH: u8 = 3;
const SEEDS: &[u32] = &[5, 10, 11,12,13,14,15];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heuristic {
    Material,
    Tactical,
}

impl Heuristic {
    fn name(self) -> &'static str {
        match self {
            Self::Material => "materielle",
            Self::Tactical => "tactique",
        }
    }

    fn evaluation(self) -> EvaluationFn {
        match self {
            Self::Material => evaluate,
            Self::Tactical => evaluate_tactical,
        }
    }
}

#[derive(Clone, Copy)]
struct Matchup {
    seed: u32,
    heuristics: [Heuristic; 2], // Bleus, Rouges
}


fn build_matchups(seeds: &[u32]) -> Vec<Matchup> {
    let mut matchups = Vec::with_capacity(seeds.len() * 2);

    for &seed in seeds {
        matchups.push(Matchup {
            seed,
            heuristics: [Heuristic::Material, Heuristic::Tactical],
        });

        matchups.push(Matchup {
            seed,
            heuristics: [Heuristic::Tactical, Heuristic::Material],
        });
    }

    matchups
}

fn initial_game(seed: u32) -> Game {
    Game::new(
        seed,
        [People::Romans; 2],
        [Controller::Ai { difficulty: Difficulty::Strategist, parallel: true }; 2],
    )
}

#[derive(Default)]
struct SearchStats {
    turns: u32,
    time: Duration,
}

impl SearchStats {
    fn mean_ms(&self) -> f64 {
        if self.turns == 0 {
            0.0
        } else {
            self.time.as_secs_f64() * 1_000.0 / f64::from(self.turns)
        }
    }
}

fn play_game(mut game: Game, matchup: Matchup, number: usize) -> (Game, [SearchStats; 2]) {
    let mut stats: [SearchStats; 2] = std::array::from_fn(|_| SearchStats::default());

    while game.outcome == Outcome::Playing {
        assert!(game.ply < MAX_TURNS, "le moteur aurait dû terminer la partie");
        let index = game.turn.index();
        let heuristic = matchup.heuristics[index];
        eprintln!(
            "Partie {number}/4 - tour {}/{} - {} ({}) : recherche profondeur {DEPTH}...",
            game.ply + 1, MAX_TURNS, game.turn.label(), heuristic.name()
        );

        let start = Instant::now();
        // Même profondeur et même parallélisme pour les deux camps.
        // L'évaluation est explicite : DEFAULT_EVALUATION n'intervient pas.
        let report = search_report_with_eval(&game, DEPTH, true, heuristic.evaluation());
        let elapsed = start.elapsed();
        assert_eq!(report.completed_depth, DEPTH);
        let action = report.action.expect("une partie en cours doit avoir un coup légal");
        stats[index].turns += 1;
        stats[index].time += elapsed;

        // Partie réelle : validation du coup et mise à jour par le moteur.
        game.apply_action(action).expect("l'IA a proposé un coup illégal");
        eprintln!("  {action:?} ({:.3} s)", elapsed.as_secs_f64());
    }
    (game, stats)
}

fn survivors(game: &Game, team: Team) -> (usize, u32) {
    let units = game.units.iter().filter(|u| u.team == team && u.alive());
    (units.clone().count(), units.map(|u| u32::from(u.hp)).sum())
}

fn main() {
    println!("partie;seed;profondeur;bleus;rouges;vainqueur_camp;vainqueur_heuristique;tours;unites_bleues;unites_rouges;pv_bleus;pv_rouges;nb_coups_bleus;nb_coups_rouges;recherche_bleus_s;recherche_rouges_s;recherche_moyenne_bleus_ms;recherche_moyenne_rouges_ms;duree_partie_s");
    let mut material_wins = 0;
    let mut tactical_wins = 0;
    let mut draws = 0;

    let matchups = build_matchups(SEEDS);
    let total_matches = matchups.len();

    for (i, matchup) in matchups.into_iter().enumerate() {
        let number = i + 1;
        let start = Instant::now();
        let (game, stats) = play_game(initial_game(matchup.seed), matchup, number);
        let duration = start.elapsed();

        let (winner_team, winner_heuristic) = match game.outcome {
            Outcome::Won(team) => {
                let winner = matchup.heuristics[team.index()];
                match winner {
                    Heuristic::Material => material_wins += 1,
                    Heuristic::Tactical => tactical_wins += 1,
                }
                (team.label(), winner.name())
            }
            Outcome::Draw => {
                draws += 1;
                ("nul", "nul")
            }
            Outcome::Playing => unreachable!("partie non terminée"),
        };
        let (blue_units, blue_hp) = survivors(&game, Team::Blue);
        let (red_units, red_hp) = survivors(&game, Team::Red);
        println!(
            "{number};{};{DEPTH};{};{};{winner_team};{winner_heuristic};{};{blue_units};{red_units};{blue_hp};{red_hp};{};{};{:.3};{:.3};{:.3};{:.3};{:.3}",
            matchup.seed,
            matchup.heuristics[0].name(),
            matchup.heuristics[1].name(),
            game.ply,
            stats[0].turns,
            stats[1].turns,
            stats[0].time.as_secs_f64(),
            stats[1].time.as_secs_f64(),
            stats[0].mean_ms(),
            stats[1].mean_ms(),
            duration.as_secs_f64(),
        );
        io::stdout().flush().expect("écriture du résultat CSV");
        eprintln!("Partie {number} terminée : {winner_heuristic}");
    }
    eprintln!("Bilan : matérielle {material_wins} victoire(s), tactique {tactical_wins} victoire(s), {draws} nul(s).");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_games_swap_heuristics_on_same_initial_positions() {
        assert_eq!(DEPTH, Difficulty::Strategist.depth());
        assert_eq!(MATCHUPS.len(), 4);
        for pair in MATCHUPS.chunks_exact(2) {
            assert_eq!(pair[0].seed, pair[1].seed);
            assert_eq!(pair[0].heuristics[0], pair[1].heuristics[1]);
            assert_eq!(pair[0].heuristics[1], pair[1].heuristics[0]);
            assert_ne!(pair[0].heuristics[0], pair[0].heuristics[1]);
            assert_eq!(initial_game(pair[0].seed), initial_game(pair[1].seed));
        }
        assert_ne!(MATCHUPS[0].seed, MATCHUPS[2].seed);
    }

    #[test]
    fn play_stops_at_engine_turn_limit() {
        // Position proche de la fin pour tester la boucle sans jouer quatre
        // parties complètes de profondeur 6 à chaque cargo test.
        let matchup = MATCHUPS[0];
        let mut game = initial_game(matchup.seed);
        game.ply = MAX_TURNS - 1;
        let (result, stats) = play_game(game, matchup, 1);
        assert_ne!(result.outcome, Outcome::Playing);
        assert_eq!(result.ply, MAX_TURNS);
        assert_eq!(stats[Team::Blue.index()].turns, 1);
        assert_eq!(stats[Team::Red.index()].turns, 0);
    }
}