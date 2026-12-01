// Exemple 066 : Conversion binaire
//
// Sortie attendue :
// 1010
// 11111111
// 1010

func en_binaire(n) {
    if n == 0 {
        return "0";
    }
    let s = "";
    while n > 0 {
        s = str(n % 2) + s;
        n = idiv(n, 2);
    }
    return s;
}
println(en_binaire(10));
println(en_binaire(255));
println(format("{:b}", 10));
