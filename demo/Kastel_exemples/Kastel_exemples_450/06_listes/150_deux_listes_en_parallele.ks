// Exemple 150 : Deux listes en parallèle
//
// Sortie attendue :
// Ana a 31 ans
// Bob a 25 ans
// Cleo a 40 ans

let noms = ["Ana", "Bob", "Cleo"];
let ages = [31, 25, 40];
for i in range(noms.size()) {
    println("{} a {} ans", noms[i], ages[i]);
}
