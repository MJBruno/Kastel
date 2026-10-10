// Exemple 102 : Fonction d'ordre supérieur
//
// Sortie attendue :
// 16
// 81
// oui!!

func appliquer_deux_fois(f, x) {
    return f(f(x));
}
println(appliquer_deux_fois(x => x + 3, 10));
println(appliquer_deux_fois(x => x * x, 3));
println(appliquer_deux_fois(s => s + "!", "oui"));
