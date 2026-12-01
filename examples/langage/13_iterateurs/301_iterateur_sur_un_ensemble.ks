// Exemple 301 : Itérateur sur un ensemble
//
// Sortie attendue :
// 18

let s = Set(5, 6, 7);
let total = 0;
let it = s.iter();
while it.has_next() {
    total += it.next();
}
println(total);
