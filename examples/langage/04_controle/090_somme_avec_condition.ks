// Exemple 090 : Somme avec condition
//
// Sortie attendue :
// 2418

let total = 0;
for n in range(1, 101) {
    if n % 3 == 0 || n % 5 == 0 {
        total += n;
    }
}
println(total);
