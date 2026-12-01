// Exemple 345 : std.math : pgcd, ppcm et nombres premiers
//
// Sortie attendue :
// 12
// 12
// [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]

import std.math;
println(math.gcd(84, 36));
println(math.lcm(4, 6));
let premiers = [];
for n in range(1, 30) {
    if math.is_prime(n) {
        premiers.add(n);
    }
}
println(premiers);
