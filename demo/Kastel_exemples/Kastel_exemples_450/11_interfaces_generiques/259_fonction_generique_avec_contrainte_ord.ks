// Exemple 259 : Fonction générique avec contrainte Ord
//
// Sortie attendue :
// 9
// 2.5
// pomme

func plus_grand<T: Ord>(a: T, b: T) -> T {
    return a > b ? a : b;
}
println(plus_grand(3, 9));
println(plus_grand(2.5, 1.5));
println(plus_grand("pomme", "poire"));
