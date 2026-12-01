// Exemple 305 : Itérateur de nombres premiers
//
// Sortie attendue :
// [2, 3, 5, 7, 11, 13, 17, 19, 23, 29]

class Premiers : Iterator<int> {
    private let courant: int = 1;
    func has_next() -> bool { return true; }
    func next() -> int {
        self.courant += 1;
        while !self.est_premier(self.courant) {
            self.courant += 1;
        }
        return self.courant;
    }
    private func est_premier(n: int) -> bool {
        let d = 2;
        while d * d <= n {
            if n % d == 0 {
                return false;
            }
            d += 1;
        }
        return true;
    }
}
let out = [];
for p in new Premiers() {
    if out.size() == 10 {
        break;
    }
    out.add(p);
}
println(out);
