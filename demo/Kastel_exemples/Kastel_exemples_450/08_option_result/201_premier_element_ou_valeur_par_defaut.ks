// Exemple 201 : Premier élément ou valeur par défaut
//
// Sortie attendue :
// 7
// -1

func premier_ou(l: List<int>, defaut: int) -> int {
    if l.is_empty() {
        return defaut;
    }
    return l[0];
}
println(premier_ou([7, 8], 0));
println(premier_ou([], -1));
