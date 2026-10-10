// Exemple 288 : Calculatrice par pattern de chaîne
//
// Sortie attendue :
// Ok(9)
// Err(division par zero)
// Err(operateur inconnu : ^)
// Ok(18)

func calculer(op: str, a: int, b: int) -> Result<int, str> {
    match op {
        "+" => { return Ok(a + b); }
        "-" => { return Ok(a - b); }
        "*" => { return Ok(a * b); }
        "/" => {
            if b == 0 {
                return Err("division par zero");
            }
            return Ok(idiv(a, b));
        }
        _ => { return Err("operateur inconnu : " + op); }
    }
}
println(calculer("+", 6, 3));
println(calculer("/", 6, 0));
println(calculer("^", 6, 3));
println(calculer("*", 6, 3));
