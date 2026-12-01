// Exemple 063 : Plus grand commun diviseur
//
// Sortie attendue :
// 6
// 1
// 25

func pgcd(a, b) {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    return a;
}
println(pgcd(48, 18));
println(pgcd(17, 5));
println(pgcd(100, 75));
