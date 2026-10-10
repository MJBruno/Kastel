// Exemple 174 : Éliminer les doublons avec un ensemble
//
// Sortie attendue :
// [1, 2, 3, 4]

let l = [4, 1, 4, 2, 1, 3];
let uniques = Set();
for x in l {
    uniques.add(x);
}
let r = uniques.to_list();
r.sort();
println(r);
