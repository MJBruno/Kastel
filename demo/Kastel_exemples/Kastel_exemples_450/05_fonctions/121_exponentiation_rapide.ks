// Exemple 121 : Exponentiation rapide
//
// Sortie attendue :
// 1073741824
// 1594323

func pow_rapide(b: int, e: int) -> int {
    if e == 0 {
        return 1;
    }
    let moitie = pow_rapide(b, idiv(e, 2));
    if e % 2 == 0 {
        return moitie * moitie;
    }
    return moitie * moitie * b;
}
println(pow_rapide(2, 30));
println(pow_rapide(3, 13));
