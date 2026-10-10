// Exemple 061 : Factorielle
//
// Sortie attendue :
// 0! = 1
// 1! = 1
// 5! = 120
// 10! = 3628800
// 15! = 1307674368000

func fact(n) {
    if n <= 1 {
        return 1;
    }
    return n * fact(n - 1);
}
for n in [0, 1, 5, 10, 15] {
    println("{}! = {}", n, fact(n));
}
