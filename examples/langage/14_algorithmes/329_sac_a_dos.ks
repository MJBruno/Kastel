// Exemple 329 : Sac à dos
//
// Sortie attendue :
// 9
// 220

func sac(poids: List<int>, valeurs: List<int>, capacite: int) -> int {
    let t: List<int> = [];
    for c in range(capacite + 1) {
        t.add(0);
    }
    for i in range(poids.size()) {
        let c = capacite;
        while c >= poids[i] {
            t[c] = max(t[c], t[c - poids[i]] + valeurs[i]);
            c -= 1;
        }
    }
    return t[capacite];
}
println(sac([1, 3, 4, 5], [1, 4, 5, 7], 7));
println(sac([10, 20, 30], [60, 100, 120], 50));
