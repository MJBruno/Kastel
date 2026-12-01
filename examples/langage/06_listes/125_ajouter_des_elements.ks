// Exemple 125 : Ajouter des éléments
//
// Sortie attendue :
// [1, 2, 3, 4]
// [99, 1, 2, 3, 4]
// [99, 1, 55, 2, 3, 4]

let l = [1, 2];
l.add(3);
l.add(4);
println(l);
l.insert(0, 99);
println(l);
l.insert(2, 55);
println(l);
