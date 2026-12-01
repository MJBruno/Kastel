// Exemple 321 : Décimal vers hexadécimal
//
// Sortie attendue :
// ff
// 1000
// beef

func vers_hex(n: int) -> str {
    let chiffres = "0123456789abcdef";
    if n == 0 {
        return "0";
    }
    let r = "";
    while n > 0 {
        r = chiffres[n % 16] + r;
        n = idiv(n, 16);
    }
    return r;
}
println(vers_hex(255));
println(vers_hex(4096));
println(vers_hex(48879));
