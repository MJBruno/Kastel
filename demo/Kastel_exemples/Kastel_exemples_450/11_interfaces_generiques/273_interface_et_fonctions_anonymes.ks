// Exemple 273 : Interface et fonctions anonymes
//
// Sortie attendue :
// [2, 4, 6, 8]
// [6, 7, 8]

interface Filtre {
    func accepte(n: int) -> bool;
}
class Pair : Filtre {
    func accepte(n: int) -> bool { return n % 2 == 0; }
}
class SuperieurA : Filtre {
    let seuil: int = 0;
    func initialize(s: int) { self.seuil = s; }
    func accepte(n: int) -> bool { return n > self.seuil; }
}
func appliquer(l: List<int>, f: Filtre) -> List<int> {
    return l.filter(x => f.accepte(x));
}
let nombres = [1, 2, 3, 4, 5, 6, 7, 8];
println(appliquer(nombres, new Pair()));
println(appliquer(nombres, new SuperieurA(5)));
