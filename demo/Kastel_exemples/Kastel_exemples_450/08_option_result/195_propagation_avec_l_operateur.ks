// Exemple 195 : Propagation avec l'opérateur ?
//
// Sortie attendue :
// Ok(42)
// Err(pas un nombre : abc)
// Err(pas un nombre : x)

func parse(s: str) -> Result<int, str> {
    if s.is_digit() {
        return Ok(s.to_int());
    }
    return Err("pas un nombre : " + s);
}
func somme(a: str, b: str) -> Result<int, str> {
    let x = parse(a)?;
    let y = parse(b)?;
    return Ok(x + y);
}
println(somme("12", "30"));
println(somme("12", "abc"));
println(somme("x", "1"));
