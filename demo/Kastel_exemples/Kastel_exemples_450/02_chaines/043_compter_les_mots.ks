// Exemple 043 : Compter les mots
//
// Sortie attendue :
// mots : 6
// {"le": 2, "chat": 1, "dort": 1, "sur": 1, "canape": 1}

let phrase = "le chat dort sur le canape";
let mots = phrase.split(" ");
println("mots : {}", mots.size());
let freq = {};
for m in mots {
    freq[m] = freq.get_or(m, 0) + 1;
}
println(freq);
