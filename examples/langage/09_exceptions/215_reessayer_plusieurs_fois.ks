// Exemple 215 : Réessayer plusieurs fois
//
// Sortie attendue :
// tentative 1 : echec temporaire
// tentative 2 : echec temporaire
// resultat 42

let tentatives = 0;
func instable() -> int {
    tentatives += 1;
    if tentatives < 3 {
        throw "echec temporaire";
    }
    return 42;
}
let resultat: Option<int> = None;
while resultat.is_none() {
    try {
        resultat = Some(instable());
    } catch (e) {
        println("tentative {} : {}", tentatives, e);
    }
}
println("resultat {}", resultat.unwrap());
