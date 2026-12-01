// Exemple 064 : Test de nombre premier
//
// Sortie attendue :
// [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37]

func est_premier(n) {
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
let premiers = [];
for n in range(2, 40) {
    if est_premier(n) {
        premiers.add(n);
    }
}
println(premiers);
