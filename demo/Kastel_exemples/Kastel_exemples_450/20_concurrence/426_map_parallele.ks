// Exemple 426 : Map parallèle
//
// Sortie attendue :
// [true, false, true, false, true]

func est_premier(n: int) -> bool {
    if n < 2 {
        return false;
    }
    let d = 2;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 1;
    }
    return true;
}
let nombres = [97, 100, 101, 561, 7919];
let taches = nombres.map(n => spawn(est_premier, n));
let reponses = taches.map(t => t.join());
println(reponses);
