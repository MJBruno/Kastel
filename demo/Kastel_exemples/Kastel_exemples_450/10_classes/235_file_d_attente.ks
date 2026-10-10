// Exemple 235 : File d'attente
//
// Sortie attendue :
// a
// b
// 1

class FileAttente {
    private let items: List<str> = [];
    func enfiler(x: str) {
        self.items.add(x);
    }
    func defiler() -> str {
        return self.items.remove_at(0);
    }
    func taille() -> int {
        return self.items.size();
    }
}
let f = new FileAttente();
f.enfiler("a");
f.enfiler("b");
f.enfiler("c");
println(f.defiler());
println(f.defiler());
println(f.taille());
