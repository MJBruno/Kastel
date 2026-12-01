// Exemple 285 : Pattern avec alternatives
//
// Sortie attendue :
// voyelle
// petit chiffre
// autre

func classe(c: str) -> str {
    match c {
        "a" | "e" | "i" | "o" | "u" | "y" => { return "voyelle"; }
        "0" | "1" | "2" | "3" | "4" => { return "petit chiffre"; }
        _ => { return "autre"; }
    }
}
println(classe("e"));
println(classe("3"));
println(classe("z"));
