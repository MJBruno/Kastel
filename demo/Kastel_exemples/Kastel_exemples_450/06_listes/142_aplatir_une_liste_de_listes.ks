// Exemple 142 : Aplatir une liste de listes
//
// Sortie attendue :
// [1, 2, 3, 4, 5, 6]

let imbrique = [[1, 2], [3], [4, 5, 6]];
let plat = [];
for sous in imbrique {
    for x in sous {
        plat.add(x);
    }
}
println(plat);
