// Exemple 317 : Inverser les mots d'une phrase
//
// Sortie attendue :
// programme un suis je
// ej sius nu emmargorp

let phrase = "je suis un programme";
let mots = phrase.split(" ");
mots.reverse();
println(mots.join(" "));
let inverses = phrase.split(" ").map(m => m.reverse());
println(inverses.join(" "));
