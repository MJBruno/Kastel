// Exemple 449 : Conversion de base quelconque
//
// Sortie attendue :
// 11111111
// 377
// ff
// 73
// 2626

func en_base(n: int, base: int) -> str {
    let chiffres = "0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0";
    }
    let r = "";
    while n > 0 {
        r = chiffres[n % base] + r;
        n = idiv(n, base);
    }
    return r;
}
println(en_base(255, 2));
println(en_base(255, 8));
println(en_base(255, 16));
println(en_base(255, 36));
println(en_base(1000, 7));
