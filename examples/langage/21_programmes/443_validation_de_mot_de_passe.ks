// Exemple 443 : Validation de mot de passe
//
// Sortie attendue :
// kastel2026 -> accepte
//   echec : 8 caracteres minimum
//   echec : au moins un chiffre
// court -> refuse
//   echec : au moins un chiffre
//   echec : pas d'espace
// sans chiffre -> refuse

func a_chiffre(s: str) -> bool {
    for c in s {
        if c.is_digit() {
            return true;
        }
    }
    return false;
}
let regles = [
    ("8 caracteres minimum", p => p.size() >= 8),
    ("au moins un chiffre", p => a_chiffre(p)),
    ("pas d'espace", p => !p.contains(" "))
];
func verifier(mdp: str) {
    let ok = true;
    for r in regles {
        if !r[1](mdp) {
            println("  echec : {}", r[0]);
            ok = false;
        }
    }
    println("{} -> {}", mdp, ok ? "accepte" : "refuse");
}
verifier("kastel2026");
verifier("court");
verifier("sans chiffre");
