// Exemple 198 : Option dans un dictionnaire
//
// Sortie attendue :
// Some(1)
// None
// 0

let d = { "a": 1 };
func chercher(cle: str) -> Option<int> {
    if d.contains(cle) {
        return Some(d[cle]);
    }
    return None;
}
println(chercher("a"));
println(chercher("b"));
println(chercher("b").unwrap_or(0));
