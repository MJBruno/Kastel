// Exemple 097 : Récursion : puissance
//
// Sortie attendue :
// 256
// 81
// 1

func puissance(base: int, exp: int) -> int {
    if exp == 0 {
        return 1;
    }
    return base * puissance(base, exp - 1);
}
println(puissance(2, 8));
println(puissance(3, 4));
println(puissance(10, 0));
