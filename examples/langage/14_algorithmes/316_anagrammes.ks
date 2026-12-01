// Exemple 316 : Anagrammes
//
// Sortie attendue :
// true
// false

func trier_lettres(s: str) -> str {
    let l: List<str> = [];
    for c in s {
        l.add(c);
    }
    l.sort();
    return l.join("");
}
func anagrammes(a: str, b: str) -> bool {
    return trier_lettres(a) == trier_lettres(b);
}
println(anagrammes("chien", "niche"));
println(anagrammes("chat", "chats"));
