# Comparaison des heuristiques (issue #22)

Les deux évaluations utilisent le même alpha-bêta exact, le même ordre de coups,
la même règle de départage et les mêmes positions. Le benchmark est séquentiel :
le parallélisme est mesuré séparément avec `examples/benchmark.rs` (issue #21).

## Protocole

```sh
cargo test --test heuristics
cargo test --example heuristics
cargo run --release --example heuristics -- 1
cargo run --release --example heuristics -- 2
cargo run --release --example heuristics -- 3
```

Sous PowerShell, pour conserver les résultats (exemple profondeur 2) :

```powershell
cargo run --release --example heuristics -- 2 | Tee-Object -FilePath heuristics-d2.csv
```

Le CSV est séparé par des points-virgules. Chaque ligne affiche le scénario,
la profondeur, l'heuristique, le critère tactique attendu, l'action retenue,
le respect du critère, la durée par appel d'évaluation en microsecondes et
la durée totale de recherche en millisecondes.

Trois répétitions par combinaison, avec un échauffement et alternance de
l'ordre des heuristiques. Le coût d'évaluation est la médiane des durées
de 1 000 appels sur le même état, divisée par 1 000. Ce microbenchmark est
une mesure de référence, pas la moyenne de toutes les feuilles effectivement
visitées. La durée totale inclut l'exploration et ses coupures alpha-bêta.
Les critères attendus sont des objectifs tactiques choisis avant les mesures,
pas une preuve que le coup est optimal à long terme.

## Situations, toutes avec les Bleus au trait

| Situation | Critère attendu |
|---|---|
| Unité menacée | Le soldat bleu (id 0) survit à toute réponse adverse immédiate. |
| Élimination possible | Éliminer le soldat rouge (id 6, 2 PV), accessible par volée après déplacement. |
| Archer à protéger | L'archer bleu (id 2) survit à toute réponse immédiate et reste à portée du soldat rouge s'il est vivant. |
| Cavalier bloqué | Sortir le cavalier (id 4) de sa poche vers (1,3). |

## Résultats à compléter après les mesures réelles

Noter la machine, le profil Cargo, la date de mesure et les profondeurs.
Pour chaque scénario, comparer le coup, le respect du critère, le temps par
évaluation et le temps de recherche. Expliquer les mauvaises décisions,
les égalités et les éventuels cas où une évaluation plus chère n'améliore
pas la décision. Les échelles de scores des évaluations sont différentes :
ne pas comparer directement leurs scores numériques.

Aucun résultat expérimental n'est fourni avant exécution.

## Choix final

Après analyse, modifier seulement `DEFAULT_EVALUATION` dans `src/ai.rs`
(`evaluate` ou `evaluate_tactical`). Pour l'instant, le jeu conserve
l'évaluation matérielle. Les fonctions publiques historiques `alpha_beta`
et `score_action` restent des références matérielles pour les tests existants.
La recherche utilisée par les deux stratégies passe par `search_report`
et donc par le choix par défaut. Le benchmark appelle explicitement
`search_report_with_eval` pour comparer les deux évaluations indépendamment.
