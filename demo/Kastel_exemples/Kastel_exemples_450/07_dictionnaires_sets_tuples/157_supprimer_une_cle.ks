// Exemple 157 : Supprimer une clé
//
// Sortie attendue :
// 2
// {"x": 1, "z": 3}
// 2

let d = { "x": 1, "y": 2, "z": 3 };
let v = d.remove("y");
println(v);
println(d);
println(d.size());
