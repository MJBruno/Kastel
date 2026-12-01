// Exemple 060 : Somme des n premiers entiers
//
// Sortie attendue :
// 55
// 5050
// 5050.0

func somme(n) {
    let total = 0;
    for i in range(1, n + 1) {
        total += i;
    }
    return total;
}
println(somme(10));
println(somme(100));
println(100 * 101 / 2);
