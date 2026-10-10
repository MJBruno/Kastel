// Exemple 212 : try imbriqués
//
// Sortie attendue :
// interne : a
// externe : b

try {
    try {
        throw "a";
    } catch (e) {
        println("interne : {}", e);
    }
    throw "b";
} catch (e) {
    println("externe : {}", e);
}
