// Exemple 430 : Calculatrice en notation polonaise inverse
//
// Sortie attendue :
// Ok(14.0)
// Ok(23.0)
// Err(division par zero)
// Err(operandes manquants)

func calculer(expr: str) -> Result<float, str> {
    let pile: List<float> = [];
    for jeton in expr.split(" ") {
        if jeton == "+" || jeton == "-" || jeton == "*" || jeton == "/" {
            if pile.size() < 2 {
                return Err("operandes manquants");
            }
            let b = pile.pop();
            let a = pile.pop();
            if jeton == "+" { pile.add(a + b); }
            else if jeton == "-" { pile.add(a - b); }
            else if jeton == "*" { pile.add(a * b); }
            else {
                if b == 0.0 {
                    return Err("division par zero");
                }
                pile.add(a / b);
            }
        } else {
            pile.add(jeton.to_float());
        }
    }
    if pile.size() != 1 {
        return Err("expression invalide");
    }
    return Ok(pile[0]);
}
println(calculer("3 4 + 2 *"));
println(calculer("10 2 8 * + 3 -"));
println(calculer("1 0 /"));
println(calculer("+"));
