// Exemple 103 : Fonction qui retourne une fonction
//
// Sortie attendue :
// 6
// 101
// 105

func additionneur(n) {
    return func(x) { return x + n; };
}
let plus5 = additionneur(5);
let plus100 = additionneur(100);
println(plus5(1));
println(plus100(1));
println(plus5(plus100(0)));
