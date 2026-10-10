// Exemple 167 : Inverser un dictionnaire
//
// Sortie attendue :
// {1: "a", 2: "b", 3: "c"}

let d = { "a": 1, "b": 2, "c": 3 };
let inv = {};
for k in d {
    inv[d[k]] = k;
}
println(inv);
