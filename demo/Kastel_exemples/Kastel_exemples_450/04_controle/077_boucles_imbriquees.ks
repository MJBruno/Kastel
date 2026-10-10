// Exemple 077 : Boucles imbriquées
//
// Sortie attendue :
// 1 2 3
// 2 4 6
// 3 6 9

for i in range(1, 4) {
    let ligne = "";
    for j in range(1, 4) {
        ligne = ligne + str(i * j) + " ";
    }
    println(ligne.trim());
}
