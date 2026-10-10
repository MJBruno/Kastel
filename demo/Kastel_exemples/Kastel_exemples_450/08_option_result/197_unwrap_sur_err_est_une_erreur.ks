// Exemple 197 : unwrap sur Err est une erreur
//
// Sortie attendue :
// unwrap a echoue

let r = Err("mauvais");
try {
    println(r.unwrap());
} catch (e) {
    println("unwrap a echoue");
}
