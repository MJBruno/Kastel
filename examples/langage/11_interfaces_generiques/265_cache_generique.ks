// Exemple 265 : Cache générique
//
// Sortie attendue :
// Some(1)
// None

class Cache<V> {
    private let donnees = {};
    func mettre(cle: str, v: V) {
        self.donnees[cle] = v;
    }
    func lire(cle: str) -> Option<V> {
        if self.donnees.contains(cle) {
            return Some(self.donnees[cle]);
        }
        return None;
    }
}
let c = new Cache<int>();
c.mettre("a", 1);
println(c.lire("a"));
println(c.lire("b"));
