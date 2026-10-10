// Exemple 164 : Copier un dictionnaire
//
// Sortie attendue :
// {"k": 1}
// {"k": 99}

let a = { "k": 1 };
let b = a.copy();
b["k"] = 99;
println(a);
println(b);
