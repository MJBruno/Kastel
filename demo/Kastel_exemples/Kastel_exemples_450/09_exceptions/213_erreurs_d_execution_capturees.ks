// Exemple 213 : Erreurs d'exécution capturées
//
// Sortie attendue :
// index invalide
// cle absente
// division par zero

let l = [1, 2, 3];
try {
    println(l[10]);
} catch (e) {
    println("index invalide");
}
let d = { "a": 1 };
try {
    println(d["z"]);
} catch (e) {
    println("cle absente");
}
try {
    println(10 / 0);
} catch (e) {
    println("division par zero");
}
