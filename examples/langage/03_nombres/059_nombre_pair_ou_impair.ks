// Exemple 059 : Nombre pair ou impair
//
// Sortie attendue :
// 1 est impair
// 2 est pair
// 7 est impair
// 10 est pair

func parite(n) {
    return n % 2 == 0 ? "pair" : "impair";
}
for n in [1, 2, 7, 10] {
    println("{} est {}", n, parite(n));
}
