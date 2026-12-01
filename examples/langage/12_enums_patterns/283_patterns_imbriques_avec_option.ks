// Exemple 283 : Patterns imbriqués avec Option
//
// Sortie attendue :
// id7
// rien

func lire(o: Option<Tuple<int, str>>) -> str {
    match o {
        Some((n, s)) => { return s + str(n); }
        None => { return "rien"; }
    }
}
println(lire(Some((7, "id"))));
println(lire(None));
