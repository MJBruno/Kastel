// Exemple 136 : Transformer avec map
//
// Sortie attendue :
// [12.0, 24.0, 36.0]
// ["ANA", "BOB"]

let prix = [10, 20, 30];
let ttc = prix.map(p => p * 1.2);
println(ttc);
let noms = ["ana", "bob"];
println(noms.map(n => n.upper()));
