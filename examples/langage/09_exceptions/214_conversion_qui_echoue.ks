// Exemple 214 : Conversion qui échoue
//
// Sortie attendue :
// 123
// -1

func lire_entier(s: str) -> int {
    try {
        return s.to_int();
    } catch (e) {
        return -1;
    }
}
println(lire_entier("123"));
println(lire_entier("abc"));
