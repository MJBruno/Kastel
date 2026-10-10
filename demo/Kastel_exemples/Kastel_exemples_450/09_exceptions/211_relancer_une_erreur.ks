// Exemple 211 : Relancer une erreur
//
// Sortie attendue :
// log : erreur interne
// recu : erreur externe

func interne() {
    throw "erreur interne";
}
func externe() {
    try {
        interne();
    } catch (e) {
        println("log : {}", e);
        throw "erreur externe";
    }
}
try {
    externe();
} catch (e) {
    println("recu : {}", e);
}
