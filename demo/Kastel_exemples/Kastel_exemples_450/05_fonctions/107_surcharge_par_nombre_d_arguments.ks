// Exemple 107 : Surcharge par nombre d'arguments
//
// Sortie attendue :
// 9.0
// 13.5

func aire(c: float) -> float {
    return c * c;
}
func aire(l: float, h: float) -> float {
    return l * h;
}
println(aire(3.0));
println(aire(3.0, 4.5));
