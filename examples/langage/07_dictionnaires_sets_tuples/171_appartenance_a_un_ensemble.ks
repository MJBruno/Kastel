// Exemple 171 : Appartenance à un ensemble
//
// Sortie attendue :
// 5

let voyelles = Set("a", "e", "i", "o", "u");
let n = 0;
for c in "intelligence" {
    if voyelles.contains(c) {
        n += 1;
    }
}
println(n);
