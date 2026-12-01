# Kastel Standard Library 1.0.0

## Statut

`std` 1.0.0 est la première API officielle stable. Les anciens modules et noms
expérimentaux peuvent être supprimés sans compatibilité rétroactive.

## Modules

`core`, `collections`, `string`, `math`, `datetime`, `io`, `fs`, `path`, `os`,
`process`, `json`, `csv`, `toml`, `yaml`, `regex`, `net`, `http`, `thread`,
`sync.*`, `statistics`, `testing`, `ops`.

## Intégration runtime

Les fichiers Rust supplémentaires de cette distribution sont :

- `src/stdlib/regex.rs`
- `src/stdlib/mod.rs`
- `src/compiler/builtin_types.rs`

Le moteur regex est implémenté directement dans le runtime Kastel/Rust et ne
dépend d'aucune crate externe. Le `Cargo.toml` officiel conserve donc une section
`[dependencies]` vide.

## Validation

Depuis le dépôt Kastel :

```powershell
cargo check
cargo test
cargo run -q --bin kastel -- test/std/smoke_std_1_0.ks
```

## Principes

- signatures publiques explicites ;
- `Result` pour les erreurs récupérables ;
- `Option` pour l'absence ;
- séparation nette fichier/chemin/JSON ;
- API réseau explicite ;
- HTTP 1.1 client séparé de TLS ;
- documentation et tests de régression ;
- API cassante assumée avant gel 1.0.

## Regex sans dépendance externe

`std.regex` est implémenté directement dans `src/stdlib/regex.rs`. Le moteur
prend en charge les littéraux, classes, classes abrégées, groupes capturants,
alternatives, ancres, quantificateurs gourmands/non-gourmands et remplacements
par groupes. Les fonctions retournent les erreurs de motif via `Result`.
