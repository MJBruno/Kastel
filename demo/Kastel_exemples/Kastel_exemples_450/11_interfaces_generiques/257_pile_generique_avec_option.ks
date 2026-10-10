// Exemple 257 : Pile générique avec Option
//
// Sortie attendue :
// Some(20)
// Some(10)
// None
// 1

class Pile<T> {
    private let items: List<T> = [];
    func empiler(x: T) { self.items.add(x); }
    func depiler() -> Option<T> {
        if self.items.is_empty() {
            return None;
        }
        return Some(self.items.pop());
    }
    func taille() -> int { return self.items.size(); }
}
let p = new Pile<int>();
p.empiler(10);
p.empiler(20);
println(p.depiler());
println(p.depiler());
println(p.depiler());
let q = new Pile<str>();
q.empiler("x");
println(q.taille());
