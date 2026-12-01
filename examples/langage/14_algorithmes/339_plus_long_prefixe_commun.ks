// Exemple 339 : Plus long préfixe commun
//
// Sortie attendue :
// fl
// ch
// true

func prefixe(mots: List<str>) -> str {
    let p = mots[0];
    for m in mots {
        while !m.starts_with(p) {
            p = p.substring(0, p.size() - 1);
        }
    }
    return p;
}
println(prefixe(["fleur", "flocon", "flore"]));
println(prefixe(["chat", "chien"]));
println(prefixe(["abc", "xyz"]).is_empty());
