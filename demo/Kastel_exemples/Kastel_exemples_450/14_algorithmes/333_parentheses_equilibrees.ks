// Exemple 333 : Parenthèses équilibrées
//
// Sortie attendue :
// true
// false
// false
// true

func equilibre(s: str) -> bool {
    let pile: List<str> = [];
    for c in s {
        if c == "(" || c == "[" || c == "{" {
            pile.add(c);
        } else if c == ")" || c == "]" || c == "}" {
            if pile.is_empty() {
                return false;
            }
            let o = pile.pop();
            if (c == ")" && o != "(") || (c == "]" && o != "[") || (c == "}" && o != "{") {
                return false;
            }
        }
    }
    return pile.is_empty();
}
println(equilibre("{[()]}"));
println(equilibre("([)]"));
println(equilibre("(("));
println(equilibre(""));
