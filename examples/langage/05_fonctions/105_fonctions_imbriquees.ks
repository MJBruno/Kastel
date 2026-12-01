// Exemple 105 : Fonctions imbriquées
//
// Sortie attendue :
// 5.0
// 13.0

func hypotenuse(a: float, b: float) -> float {
    func carre(x: float) -> float {
        return x * x;
    }
    return sqrt(carre(a) + carre(b));
}
println(hypotenuse(3.0, 4.0));
println(hypotenuse(5.0, 12.0));
