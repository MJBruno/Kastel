# 450 exemples Kastel

Exemples écrits pour la version actuelle de Kastel (archive `Kasteliz.zip`) et sa bibliothèque standard.
Chaque exemple est un fichier `.ks` accompagné d'un fichier `.expected` (sortie attendue), rangés en 21 dossiers thématiques.
Le détail est dans `INDEX.md`.

## Lancer un exemple

    kastel 05_fonctions/103_fonction_qui_retourne_une_fonction.ks

La sortie attendue est aussi recopiée en commentaire dans l'en-tête de chaque `.ks`.

## Les lancer tous avec le test runner du dépôt

Copier ce dossier dans le dépôt (par exemple `test/exemples_450`), puis :

    cargo run --bin test_runner -- test/exemples_450

Le runner compare la sortie de chaque `.ks` à son `.expected`. Pour vérifier sans cargo :

    python verifier_exemples.py kastel .

## Important : comment ces exemples ont été validés

Aucun compilateur Rust n'était disponible pendant leur création. La sortie attendue a été calculée par un interpréteur
de contrôle écrit en Python d'après le lexer, le parseur et la bibliothèque standard fournis, qui exécute les vrais modules
`std/*.ks`. Les exemples n'ont donc PAS été passés dans le vrai compilateur ni dans son vérificateur de types.
Si un exemple échoue chez vous, c'est soit une règle de typage que l'interpréteur de contrôle ne connaît pas, soit une
différence de comportement d'une méthode native. Renvoyez-moi le message d'erreur et le numéro de l'exemple.

## Conventions respectées

- Pas d'interpolation de chaînes : `println("x = {}", x)` ou `format(...)`.
- `match` utilisé comme instruction, toujours exhaustif (`_` si besoin).
- Variables initialisées à `None` annotées `Option<T>` ou `dynamic`.
- Parenthèses autour des opérateurs bit à bit dans les comparaisons.
- Génériques appelés avec des arguments typés (`channel<int>()`).
- Sorties déterministes : pas d'horloge, pas d'aléatoire, tâches jointes avant d'afficher.
- Les exemples `std.fs` créent puis suppriment de petits fichiers `kastel_exemple_*.txt` dans le dossier courant.
