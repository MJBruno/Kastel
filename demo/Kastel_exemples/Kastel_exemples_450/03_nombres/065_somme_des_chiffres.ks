// Exemple 065 : Somme des chiffres
//
// Sortie attendue :
// 15
// 27

func somme_chiffres(n) {
    let s = 0;
    while n > 0 {
        s += n % 10;
        n = idiv(n, 10);
    }
    return s;
}
println(somme_chiffres(12345));
println(somme_chiffres(999));
