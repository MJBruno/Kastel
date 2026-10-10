// Exemple 069 : Moyenne d'une liste
//
// Sortie attendue :
// 12.0
// 1.67

func moyenne(valeurs) {
    let total = 0.0;
    for v in valeurs {
        total += v;
    }
    return total / valeurs.size();
}
println(moyenne([10, 12, 14]));
println("{:.2f}", moyenne([1, 2, 2]));
