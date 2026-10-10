// Exemple 256 : Interface générique
//
// Sortie attendue :
// 2

interface Conteneur<T> {
    func ajouter(x: T);
    func taille() -> int;
}
class ListeEntiers : Conteneur<int> {
    private let items: List<int> = [];
    func ajouter(x: int) { self.items.add(x); }
    func taille() -> int { return self.items.size(); }
}
let l = new ListeEntiers();
l.ajouter(4);
l.ajouter(8);
println(l.taille());
