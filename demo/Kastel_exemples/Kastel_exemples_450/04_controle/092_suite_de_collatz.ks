// Exemple 092 : Suite de Collatz
//
// Sortie attendue :
// 111

let n = 27;
let etapes = 0;
while n != 1 {
    if n % 2 == 0 {
        n = idiv(n, 2);
    } else {
        n = 3 * n + 1;
    }
    etapes += 1;
}
println(etapes);
