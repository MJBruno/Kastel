// Exemple 307 : Itérer sur les entrées d'un dictionnaire
//
// Sortie attendue :
// 6

let d = { "un": 1, "deux": 2, "trois": 3 };
let it = d.entries().iter();
let total = 0;
while it.has_next() {
    let e = it.next();
    total += e[1];
}
println(total);
