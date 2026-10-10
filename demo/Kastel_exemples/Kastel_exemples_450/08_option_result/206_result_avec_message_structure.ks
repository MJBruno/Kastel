// Exemple 206 : Result avec message structuré
//
// Sortie attendue :
// erreur 1 : nom vide
// contenu de a.txt

type Erreur = { code: int, message: str };
func ouvrir(nom: str) -> Result<str, Erreur> {
    if nom == "" {
        return Err({ code: 1, message: "nom vide" });
    }
    return Ok("contenu de " + nom);
}
match ouvrir("") {
    Ok(c) => println(c),
    Err(e) => println("erreur {} : {}", e.code, e.message),
}
println(ouvrir("a.txt").unwrap());
