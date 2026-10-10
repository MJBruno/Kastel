// Exemple 274 : Une énumération
//
// Sortie attendue :
// Couleur.Vert
// true
// false

enum Couleur { Rouge, Vert, Bleu }
let c = Couleur.Vert;
println(c);
println(c == Couleur.Vert);
println(c == Couleur.Rouge);
