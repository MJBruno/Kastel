// Exemple 249 : Itérateur personnalisé
//
// Sortie attendue :
// 3
// 4
// 5
// 6

class Compte {
    private let courant: int = 0;
    private let fin: int = 0;
    func initialize(debut: int, fin: int) {
        self.courant = debut;
        self.fin = fin;
    }
    func has_next() -> bool {
        return self.courant < self.fin;
    }
    func next() -> int {
        let v = self.courant;
        self.courant += 1;
        return v;
    }
}
for n in new Compte(3, 7) {
    println(n);
}
