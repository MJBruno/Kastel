// Exemple 123 : Fonction pure et état externe
//
// Sortie attendue :
// 12
// 13
// 12

let total = 0;
func ajouter(n: int) {
    total += n;
}
func calculer(a: int, b: int) -> int {
    return a + b;
}
ajouter(5);
ajouter(7);
println(total);
println(calculer(total, 1));
println(total);
