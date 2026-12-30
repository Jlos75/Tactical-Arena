use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use tactical_arena::{
    ai::{evaluate, evaluate_tactical, search_report_with_eval, EvaluationFn, SearchReport},
    model::*,
};

const REPETITIONS: usize = 3;
const EVALUATIONS_PER_SAMPLE: usize = 1_000;

struct Scenario {
    name: &'static str,
    expected: &'static str,
    game: Game,
    criterion: fn(&Game) -> bool,
}

#[derive(Default)]
struct Samples {
    evaluation_times: Vec<Duration>,
    search_times: Vec<Duration>,
    report: Option<SearchReport>,
}

fn position(units: &[(u8, Pos, u8)]) -> Game {
    let mut game = Game::new(42, [People::Romans; 2], [Controller::Human; 2]);
    game.tiles = [[Tile::Grass; SIZE]; SIZE];
    for unit in &mut game.units {
        unit.hp = 0;
    }
    for &(id, pos, hp) in units {
        let unit = game.units.iter_mut().find(|u| u.id == id).unwrap();
        unit.pos = pos;
        unit.hp = hp;
        unit.shield = false;
        unit.special_used = false;
    }
    game
}

// Vérifie que l'unité reste vivante quelle que soit la réponse légale immédiate.
// Ce critère est calculé hors de la mesure de temps.
fn survives_reply(game: &Game, id: u8) -> bool {
    if game.unit(id).is_none() {
        return false;
    }
    for reply in game.legal_actions() {
        if let Action::Activate { effect, .. } = reply {
            if effect.target() == Some(id) {
                let mut next = game.clone();
                next.apply_action(reply).unwrap();
                if next.unit(id).is_none() {
                    return false;
                }
            }
        }
    }
    true
}

fn archer_protected(game: &Game) -> bool {
    if !survives_reply(game, 2) {
        return false;
    }
    let archer = game.unit(2).unwrap();
    game.unit(6)
        .is_none_or(|enemy| archer.pos.distance(enemy.pos) <= u16::from(archer.stats.range))
}

fn scenarios() -> [Scenario; 4] {
    let mut cavalry = position(&[(4, Pos::new(3, 3), 2), (6, Pos::new(6, 3), 4)]);
    // Le seul passage immédiat est à gauche, avec une sortie à (1, 3).
    for (x, y) in [(2, 2), (3, 2), (4, 2), (4, 3), (2, 4), (3, 4), (4, 4)] {
        cavalry.tiles[y][x] = Tile::Rock;
    }

    [
        Scenario {
            name: "unite_menacee",
            expected: "soldat protege contre la prochaine reponse",
            game: position(&[(0, Pos::new(2, 2), 2), (6, Pos::new(4, 2), 4)]),
            criterion: |g| survives_reply(g, 0),
        },
        Scenario {
            name: "elimination_possible",
            expected: "soldat ennemi elimine pendant le tour",
            game: position(&[
                (2, Pos::new(1, 3), 1),
                (6, Pos::new(5, 3), 2),
                (8, Pos::new(7, 7), 1),
            ]),
            criterion: |g| g.unit(6).is_none(),
        },
        Scenario {
            name: "archer_a_proteger",
            expected: "archer en securite et a portee du soldat",
            game: position(&[
                (2, Pos::new(2, 2), 1),
                (0, Pos::new(0, 0), 4),
                (6, Pos::new(4, 2), 4),
            ]),
            criterion: archer_protected,
        },
        Scenario {
            name: "cavalier_bloque",
            expected: "cavalier sorti de la poche en (1,3)",
            game: cavalry,
            criterion: |g| g.unit(4).map(|u| u.pos) == Some(Pos::new(1, 3)),
        },
    ]
}

fn median(times: &mut [Duration]) -> Duration {
    times.sort_unstable();
    times[times.len() / 2]
}

fn main() {
    let depth = std::env::args()
        .nth(1)
        .map(|s| s.parse::<u8>().expect("profondeur entière"))
        .unwrap_or(2);
    assert!((1..=6).contains(&depth), "profondeur entre 1 et 6");

    let heuristics: [(&str, EvaluationFn); 2] =
        [("materielle", evaluate), ("tactique", evaluate_tactical)];

    println!("scenario;profondeur;heuristique;critere_attendu;action;critere_atteint;eval_us;recherche_ms");
    for scenario in scenarios() {
        let game = &scenario.game;
        let before = game.clone();
        let mut samples: [Samples; 2] = std::array::from_fn(|_| Samples::default());

        // Échauffement et alternance de l'ordre des deux méthodes.
        for (_, evaluation) in heuristics {
            black_box(evaluation(black_box(game), game.turn));
            black_box(search_report_with_eval(game, 1, false, evaluation));
        }
        for repetition in 0..REPETITIONS {
            for offset in 0..heuristics.len() {
                let index = (repetition + offset) % heuristics.len();
                let (_, evaluation) = heuristics[index];
                let sample = &mut samples[index];

                let start = Instant::now();
                for _ in 0..EVALUATIONS_PER_SAMPLE {
                    black_box(evaluation(black_box(game), game.turn));
                }
                sample.evaluation_times.push(start.elapsed());

                let start = Instant::now();
                let report = black_box(search_report_with_eval(game, depth, false, evaluation));
                sample.search_times.push(start.elapsed());
                assert_eq!(report.completed_depth, depth);

                if let Some(previous) = sample.report {
                    assert_eq!(report, previous, "recherche non déterministe");
                }
                sample.report = Some(report);
            }
        }
        assert_eq!(*game, before);

        for (index, (name, _)) in heuristics.iter().enumerate() {
            let sample = &mut samples[index];
            let report = sample.report.unwrap();
            let action = report.action.expect("position jouable");
            assert!(game.legal_actions().contains(&action));

            let mut after = game.clone();
            after.apply_action(action).unwrap();
            let ok = (scenario.criterion)(&after);
            let eval_us = median(&mut sample.evaluation_times).as_secs_f64() * 1_000_000.0
                / EVALUATIONS_PER_SAMPLE as f64;
            let search_ms = median(&mut sample.search_times).as_secs_f64() * 1_000.0;

            println!(
                "{};{};{};{};{:?};{};{:.3};{:.3}",
                scenario.name, depth, name, scenario.expected, action, ok, eval_us, search_ms
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scenario_has_a_legal_move_meeting_its_criterion() {
        for scenario in scenarios() {
            assert!(
                scenario.game.legal_actions().into_iter().any(|action| {
                    let mut after = scenario.game.clone();
                    after.apply_action(action).unwrap();
                    (scenario.criterion)(&after)
                }),
                "aucun coup ne satisfait le critère du scénario {}",
                scenario.name
            );
        }
    }
}
