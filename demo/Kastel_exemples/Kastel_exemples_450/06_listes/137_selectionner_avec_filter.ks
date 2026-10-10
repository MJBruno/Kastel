// Exemple 137 : Sélectionner avec filter
//
// Sortie attendue :
// [8, 12, 20]
// [3, 5, 1]

let l = [3, 8, 12, 5, 20, 1];
println(l.filter(x => x > 5));
println(l.filter(x => x % 2 == 1));
