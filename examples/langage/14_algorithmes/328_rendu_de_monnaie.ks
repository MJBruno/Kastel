// Exemple 328 : Rendu de monnaie
//
// Sortie attendue :
// 6
// 2
// true

func rendu(pieces: List<int>, somme: int) -> int {
    let inf = 1000000;
    let t: List<int> = [0];
    for s in range(1, somme + 1) {
        let meilleur = inf;
        for p in pieces {
            if p <= s && t[s - p] + 1 < meilleur {
                meilleur = t[s - p] + 1;
            }
        }
        t.add(meilleur);
    }
    return t[somme];
}
println(rendu([1, 5, 10, 25], 63));
println(rendu([1, 3, 4], 6));
println(rendu([2], 7) >= 1000000);
