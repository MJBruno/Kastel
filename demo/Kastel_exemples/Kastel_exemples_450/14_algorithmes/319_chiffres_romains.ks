// Exemple 319 : Chiffres romains
//
// Sortie attendue :
// MCMXCIV
// MMXXVI
// XLIX

func romain(n: int) -> str {
    let valeurs = [1000, 900, 500, 400, 100, 90, 50, 40, 10, 9, 5, 4, 1];
    let symboles = ["M", "CM", "D", "CD", "C", "XC", "L", "XL", "X", "IX", "V", "IV", "I"];
    let r = "";
    for i in range(valeurs.size()) {
        while n >= valeurs[i] {
            r = r + symboles[i];
            n -= valeurs[i];
        }
    }
    return r;
}
println(romain(1994));
println(romain(2026));
println(romain(49));
