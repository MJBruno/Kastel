// Exemple 299 : Chaîne d'itérateurs
//
// Sortie attendue :
// [20, 40, 60]

let resultat = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]
    .iter()
    .filter(x => x % 2 == 0)
    .map(x => x * 10)
    .take(3)
    .collect();
println(resultat);
