// Exemple 096 : Paramètres typés et retour float
//
// Sortie attendue :
// 12.57
// 0.79

func aire_cercle(rayon: float) -> float {
    return 3.14159 * rayon * rayon;
}
println("{:.2f}", aire_cercle(2.0));
println("{:.2f}", aire_cercle(0.5));
