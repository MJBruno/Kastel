// Exemple 040 : Compter les voyelles
//
// Sortie attendue :
// voyelles : 5

let s = "programmation";
let n = 0;
for c in s {
    if c == "a" || c == "e" || c == "i" || c == "o" || c == "u" {
        n += 1;
    }
}
println("voyelles : {}", n);
