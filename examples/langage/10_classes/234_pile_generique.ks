// Exemple 234 : Pile générique
//
// Sortie attendue :
// 3
// 2
// false

class Pile {
    private let elements: List<int> = [];
    func empiler(x: int) {
        self.elements.add(x);
    }
    func depiler() -> int {
        return self.elements.pop();
    }
    func taille() -> int {
        return self.elements.size();
    }
    func est_vide() -> bool {
        return self.elements.is_empty();
    }
}
let p = new Pile();
p.empiler(1);
p.empiler(2);
p.empiler(3);
println(p.depiler());
println(p.taille());
println(p.est_vide());
