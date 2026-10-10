// Exemple 208 : Bloc finally
//
// Sortie attendue :
// travail
// nettoyage
// erreur x
// toujours execute

try {
    println("travail");
} finally {
    println("nettoyage");
}
try {
    throw "x";
} catch (e) {
    println("erreur {}", e);
} finally {
    println("toujours execute");
}
