// Exemple 272 : Capacité Add pour une fonction générique
//
// Sortie attendue :
// 5
// 3.5
// 12

import std.ops { Add };
class Monnaie : Add {
    let valeur: int = 0;
    func initialize(v: int) { self.valeur = v; }
    func add(autre: Monnaie) -> Monnaie {
        return new Monnaie(self.valeur + autre.valeur);
    }
}
func additionner<T: Add>(a: T, b: T) -> T {
    return a + b;
}
println(additionner(2, 3));
println(additionner(1.5, 2.0));
println(additionner(new Monnaie(5), new Monnaie(7)).valeur);
