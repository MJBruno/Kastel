// Exemple 300 : Itérateur sur une chaîne
//
// Sortie attendue :
// ["A", "B", "C"]

let it = "abc".iter();
let out = [];
while it.has_next() {
    out.add(it.next().upper());
}
println(out);
