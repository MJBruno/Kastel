// Exemple 192 : Division sûre
//
// Sortie attendue :
// Ok(5)
// Err(division par zero)

func diviser(a: int, b: int) -> Result<int, str> {
    if b == 0 {
        return Err("division par zero");
    }
    return Ok(idiv(a, b));
}
println(diviser(10, 2));
println(diviser(1, 0));
