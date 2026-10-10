// Exemple 220 : Assertions maison
//
// Sortie attendue :
// premier ok
// assertion : 2 n'est pas plus grand que 3

func exiger(cond: bool, msg: str) {
    if !cond {
        throw msg;
    }
}
try {
    exiger(1 + 1 == 2, "maths cassees");
    println("premier ok");
    exiger(2 > 3, "2 n'est pas plus grand que 3");
    println("jamais");
} catch (e) {
    println("assertion : {}", e);
}
