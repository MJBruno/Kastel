// Exemple 177 : Tuples en retour de fonction
//
// Sortie attendue :
// quotient 3 reste 2

func divmod(a: int, b: int) -> Tuple<int, int> {
    return (idiv(a, b), a % b);
}
let r = divmod(17, 5);
println("quotient {} reste {}", r[0], r[1]);
