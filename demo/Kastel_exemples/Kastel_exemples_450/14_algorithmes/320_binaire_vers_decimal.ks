// Exemple 320 : Binaire vers décimal
//
// Sortie attendue :
// 10
// 255
// 32

func vers_decimal(b: str) -> int {
    let r = 0;
    for c in b {
        r = r * 2 + (c == "1" ? 1 : 0);
    }
    return r;
}
println(vers_decimal("1010"));
println(vers_decimal("11111111"));
println(vers_decimal("100000"));
