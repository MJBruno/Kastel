// Exemple 204 : Convertir un texte en entier sans erreur
//
// Sortie attendue :
//   42 -> Some(42)
//  4x2 -> None
//      -> None
//  007 -> Some(7)

func vers_entier(s: str) -> Option<int> {
    if s.is_digit() {
        return Some(s.to_int());
    }
    return None;
}
for s in ["42", "4x2", "", "007"] {
    println("{:>4} -> {}", s, vers_entier(s));
}
