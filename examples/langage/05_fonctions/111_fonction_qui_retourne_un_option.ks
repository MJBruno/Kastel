// Exemple 111 : Fonction qui retourne un Option
//
// Sortie attendue :
// Some(7)
// None
// 9

func racine_entiere(n: int) -> Option<int> {
    if n < 0 {
        return None;
    }
    let r = 0;
    while (r + 1) * (r + 1) <= n {
        r += 1;
    }
    return Some(r);
}
println(racine_entiere(50));
println(racine_entiere(-1));
println(racine_entiere(81).unwrap());
