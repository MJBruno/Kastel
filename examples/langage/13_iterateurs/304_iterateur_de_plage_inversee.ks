// Exemple 304 : Itérateur de plage inversée
//
// Sortie attendue :
// 5 4 3 2 1 

class Decompte: Iterator<int> {
    private let n: int = 0;

    func initialize(n: int) { self.n = n; }

    func has_next() -> bool { return self.n > 0; }

    func next() -> int {
        let v = self.n;
        self.n -= 1;
        return v;
    }
}

for x in new Decompte(5) {
    print(str(x) + " ");
}
println("");