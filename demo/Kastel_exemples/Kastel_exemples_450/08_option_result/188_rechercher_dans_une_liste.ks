// Exemple 188 : Rechercher dans une liste
//
// Sortie attendue :
// Some(2)
// None

func trouver(l: List<int>, cible: int) -> Option<int> {
    for i in range(l.size()) {
        if l[i] == cible {
            return Some(i);
        }
    }
    return None;
}
println(trouver([5, 6, 7], 7));
println(trouver([5, 6, 7], 1));
