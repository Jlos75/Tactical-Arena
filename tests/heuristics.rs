use tactical_arena::{
    ai::{evaluate, evaluate_tactical, search_report_with_eval, EvaluationFn},
    model::*,
};

fn two_soldiers() -> Game {
    let mut game = Game::new(42, [People::Romans; 2], [Controller::Human; 2]);
    game.tiles = [[Tile::Grass; SIZE]; SIZE];
    for unit in &mut game.units {
        if unit.id != 0 && unit.id != 6 {
            unit.hp = 0;
        }
    }
    game.units[0].pos = Pos::new(3, 3);
    game.units[6].pos = Pos::new(7, 7);
    game
}

fn minimax(game: &Game, depth: u8, root: Team, evaluation: EvaluationFn) -> i32 {
    if depth == 0 || game.outcome != Outcome::Playing {
        return evaluation(game, root);
    }

    let scores = game.legal_actions().into_iter().map(|action| {
        let mut next = game.clone();
        next.apply_action(action).unwrap();
        minimax(&next, depth - 1, root, evaluation)
    });
    if game.turn == root {
        scores.max().unwrap()
    } else {
        scores.min().unwrap()
    }
}

#[test]
fn both_heuristics_match_minimax_and_parallel() {
    let mut game = two_soldiers();
    game.tiles = [[Tile::Rock; SIZE]; SIZE];
    game.units[0].pos = Pos::new(1, 1);
    game.units[6].pos = Pos::new(3, 1);
    for x in 1..=3 {
        game.tiles[1][x] = Tile::Grass;
    }

    let before = game.clone();
    for evaluation in [evaluate as EvaluationFn, evaluate_tactical] {
        for depth in 1..=3 {
            // max_by_key départage par le dernier maximum, comme select().
            let expected = game.legal_actions().into_iter().max_by_key(|&action| {
                let mut next = game.clone();
                next.apply_action(action).unwrap();
                minimax(&next, depth - 1, game.turn, evaluation)
            });

            let sequential = search_report_with_eval(&game, depth, false, evaluation);
            let parallel = search_report_with_eval(&game, depth, true, evaluation);
            assert_eq!(sequential.action, expected);
            assert_eq!(sequential.completed_depth, depth);
            assert_eq!(parallel, sequential);
            assert_eq!(game, before);
        }
    }
}

fn prefer_east(game: &Game, root: Team) -> i32 {
    let x = game.unit(0).map_or(0, |unit| i32::from(unit.pos.x));
    if root == Team::Blue {
        x
    } else {
        -x
    }
}

fn prefer_west(game: &Game, root: Team) -> i32 {
    -prefer_east(game, root)
}

#[test]
fn search_uses_the_requested_leaf_evaluator() {
    let game = two_soldiers();
    let before = game.clone();
    for (evaluation, expected_x) in [(prefer_east as EvaluationFn, 4), (prefer_west, 2)] {
        // Deux évaluations opposées doivent sélectionner des directions opposées.
        // On vérifie à profondeur 2 pour couvrir la propagation récursive.
        for parallel in [false, true] {
            let report = search_report_with_eval(&game, 2, parallel, evaluation);
            match report.action {
                Some(Action::Activate {
                    unit: 0,
                    to: Some(pos),
                    ..
                }) => assert_eq!(pos.x, expected_x),
                action => panic!("déplacement attendu, obtenu {action:?}"),
            }
            assert_eq!(report.completed_depth, 2);
            assert_eq!(game, before);
        }
    }
}

#[test]
fn heuristic_search_no_action_for_terminal_or_zero_depth() {
    let mut game = two_soldiers();

    for evaluation in [evaluate as EvaluationFn, evaluate_tactical] {
        let zero = search_report_with_eval(&game, 0, false, evaluation);
        assert!(zero.action.is_none());
        assert_eq!(zero.completed_depth, 0);
    }

    game.outcome = Outcome::Won(Team::Blue);
    for evaluation in [evaluate as EvaluationFn, evaluate_tactical] {
        for parallel in [false, true] {
            let finished = search_report_with_eval(&game, 3, parallel, evaluation);
            assert!(finished.action.is_none());
            assert_eq!(finished.completed_depth, 0);
        }
    }
}
