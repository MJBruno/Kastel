// Exemple 117 : Pipeline de transformations
//
// Sortie attendue :
// 47

let etapes = [x => x + 1, x => x * 10, x => x - 3];
let valeur = 4;
for f in etapes {
    valeur = f(valeur);
}
println(valeur);
