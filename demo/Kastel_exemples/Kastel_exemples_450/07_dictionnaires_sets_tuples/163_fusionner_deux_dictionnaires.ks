// Exemple 163 : Fusionner deux dictionnaires
//
// Sortie attendue :
// {"x": 1, "y": 20, "z": 30}
// {"y": 20, "z": 30}

let a = { "x": 1, "y": 2 };
let b = { "y": 20, "z": 30 };
a.update(b);
println(a);
println(b);
