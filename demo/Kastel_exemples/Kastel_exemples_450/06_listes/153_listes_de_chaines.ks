// Exemple 153 : Listes de chaînes
//
// Sortie attendue :
// ["soleil", "brille"]
// [2, 6, 6, 3, 2, 3]

let mots = "le soleil brille sur la mer".split(" ");
let longs = mots.filter(m => m.size() > 3);
println(longs);
println(mots.map(m => m.size()));
