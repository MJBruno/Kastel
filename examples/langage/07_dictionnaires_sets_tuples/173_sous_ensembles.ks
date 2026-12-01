// Exemple 173 : Sous-ensembles
//
// Sortie attendue :
// true
// true
// false

let petit = Set(1, 2);
let grand = Set(1, 2, 3);
println(petit.is_subset(grand));
println(grand.is_superset(petit));
println(grand.is_subset(petit));
