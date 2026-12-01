// Exemple 292 : Pile d'opérations avec match
//
// Sortie attendue :
// Ok(14)
// Err(pile insuffisante)
// Ok(14)

func evaluer(jetons: List<str>) -> Result<int, str> {
    let pile: List<int> = [];
    for j in jetons {
        match j {
            "+" | "-" | "*" => {
                if pile.size() < 2 {
                    return Err("pile insuffisante");
                }
                let b = pile.pop();
                let a = pile.pop();
                if j == "+" {
                    pile.add(a + b);
                } else if j == "-" {
                    pile.add(a - b);
                } else {
                    pile.add(a * b);
                }
            }
            _ => { pile.add(j.to_int()); }
        }
    }
    if pile.size() != 1 {
        return Err("expression invalide");
    }
    return Ok(pile[0]);
}
println(evaluer(["3", "4", "+", "2", "*"]));
println(evaluer(["1", "+"]));
println(evaluer(["5", "1", "2", "+", "4", "*", "+", "3", "-"]));
