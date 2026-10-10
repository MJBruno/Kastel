// Exemple 161 : Compter les occurrences
//
// Sortie attendue :
// {"a": 5, "b": 2, "r": 2, "c": 1, "d": 1}

let texte = "abracadabra";
let compte = {};
for c in texte {
    compte[c] = compte.get_or(c, 0) + 1;
}
println(compte);
