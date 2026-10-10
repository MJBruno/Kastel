// Exemple 336 : Problème de Josèphe
//
// Sortie attendue :
// 4
// 5

func josephe(n: int, k: int) -> int {
    let personnes: List<int> = [];
    for i in range(1, n + 1) {
        personnes.add(i);
    }
    let pos = 0;
    while personnes.size() > 1 {
        pos = (pos + k - 1) % personnes.size();
        personnes.remove_at(pos);
    }
    return personnes[0];
}
println(josephe(7, 3));
println(josephe(10, 2));
