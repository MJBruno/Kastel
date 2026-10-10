// Exemple 216 : Libérer une ressource avec finally
//
// Sortie attendue :
// ressource fermee
// erreur : panne
// false

let ouvert = false;
func utiliser() {
    ouvert = true;
    try {
        throw "panne";
    } finally {
        ouvert = false;
        println("ressource fermee");
    }
}
try {
    utiliser();
} catch (e) {
    println("erreur : {}", e);
}
println(ouvert);
