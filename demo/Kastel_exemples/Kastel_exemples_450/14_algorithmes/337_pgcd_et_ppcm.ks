// Exemple 337 : Pgcd et ppcm
//
// Sortie attendue :
// 12
// 12
// 42

func pgcd(a: int, b: int) -> int {
    return b == 0 ? a : pgcd(b, a % b);
}
func ppcm(a: int, b: int) -> int {
    return idiv(a * b, pgcd(a, b));
}
println(pgcd(84, 36));
println(ppcm(4, 6));
println(ppcm(21, 6));
