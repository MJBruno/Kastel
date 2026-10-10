// Exemple 114 : Table de dispatch avec un dictionnaire
//
// Sortie attendue :
// add : 17
// sub : 7
// mul : 60

let ops = {
    "add": (a, b) => a + b,
    "sub": (a, b) => a - b,
    "mul": (a, b) => a * b
};
for nom in ["add", "sub", "mul"] {
    let f = ops.get(nom);
    println("{} : {}", nom, f(12, 5));
}
