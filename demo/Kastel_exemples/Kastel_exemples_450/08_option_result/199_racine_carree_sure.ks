// Exemple 199 : Racine carrée sûre
//
// Sortie attendue :
// Ok(5.0)
// Err(negatif)

func racine(x: float) -> Result<float, str> {
    if x < 0.0 {
        return Err("negatif");
    }
    return Ok(sqrt(x));
}
println(racine(25.0));
println(racine(-1.0));
