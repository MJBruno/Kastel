// Exemple 271 : Méthode générique
//
// Sortie attendue :
// 4
// 0
// a

class Outils {
    static func premier_ou<T>(xs: List<T>, defaut: T) -> T {
        if xs.is_empty() {
            return defaut;
        }
        return xs[0];
    }
}
println(Outils.premier_ou([4, 5], 0));
println(Outils.premier_ou([], 0));
println(Outils.premier_ou(["a"], "z"));
