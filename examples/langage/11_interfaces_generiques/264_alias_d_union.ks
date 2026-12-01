// Exemple 264 : Alias d'union
//
// Sortie attendue :
// id=42
// id=abc

type Identifiant = int | str;
func decrire(id: Identifiant) -> str {
    return "id=" + str(id);
}
println(decrire(42));
println(decrire("abc"));
