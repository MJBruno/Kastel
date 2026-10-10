// Exemple 207 : Lever et attraper une erreur
//
// Sortie attendue :
// capture : quelque chose a mal tourne
// suite du programme

try {
    throw "quelque chose a mal tourne";
} catch (e) {
    println("capture : {}", e);
}
println("suite du programme");
