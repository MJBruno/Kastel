// Exemple 141 : Supprimer les doublons
//
// Sortie attendue :
// [1, 2, 3, 4]

let l = [1, 2, 2, 3, 1, 4, 3];
let uniques = [];
for x in l {
    if !uniques.contains(x) {
        uniques.add(x);
    }
}
println(uniques);
