// Exemple 263 : Alias de type générique
//
// Sortie attendue :
// 1
// un

type Pair<A, B> = { first: A, second: B };
func faire_paire<A, B>(a: A, b: B) -> Pair<A, B> {
    return { first: a, second: b };
}
let p = faire_paire(1, "un");
println(p.first);
println(p.second);
