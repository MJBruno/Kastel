// Exemple 209 : Fonction qui lève une erreur
//
// Sortie attendue :
// 3.0
// erreur : racine d'un negatif

func racine(x: float) -> float {
    if x < 0.0 {
        throw "racine d'un negatif";
    }
    return sqrt(x);
}
try {
    println(racine(9.0));
    println(racine(-1.0));
    println("jamais affiche");
} catch (e) {
    println("erreur : {}", e);
}
