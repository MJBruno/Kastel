// Exemple 221 : Convertir une erreur en Result
//
// Sortie attendue :
// Ok(15)
// Err(echec : boom)

func essayer(f) -> Result<int, str> {
    try {
        return Ok(f());
    } catch (e) {
        return Err("echec : " + str(e));
    }
}
println(essayer(() => 10 + 5));
println(essayer(() => { throw "boom"; }));
