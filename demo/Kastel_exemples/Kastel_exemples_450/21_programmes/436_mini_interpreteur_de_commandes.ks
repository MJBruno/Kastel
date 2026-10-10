// Exemple 436 : Mini interpréteur de commandes
//
// Sortie attendue :
// push 4 -> ok
// push 6 -> ok
// size -> 2
// sum -> 10
// pop -> 6
// pop -> 4
// pop -> pile vide
// jump -> commande inconnue : jump

func executer(cmd: str, pile: List<int>) -> str {
    let morceaux = cmd.split(" ");
    match morceaux[0] {
        "push" => {
            pile.add(morceaux[1].to_int());
            return "ok";
        }
        "pop" => {
            if pile.is_empty() {
                return "pile vide";
            }
            return str(pile.pop());
        }
        "size" => { return str(pile.size()); }
        "sum" => {
            let s = 0;
            for x in pile { s += x; }
            return str(s);
        }
        _ => { return "commande inconnue : " + morceaux[0]; }
    }
}
let pile: List<int> = [];
for c in ["push 4", "push 6", "size", "sum", "pop", "pop", "pop", "jump"] {
    println("{} -> {}", c, executer(c, pile));
}
