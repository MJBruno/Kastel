// Exemple 303 : Itérateur de Fibonacci
//
// Sortie attendue :
// [0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89]

class Fibonacci {
    private let a: int = 0;
    private let b: int = 1;
    func has_next() -> bool { return true; }
    func next() -> int {
        let r = self.a;
        let t = self.a + self.b;
        self.a = self.b;
        self.b = t;
        return r;
    }
}
let out = [];
for x in new Fibonacci() {
    if x > 100 {
        break;
    }
    out.add(x);
}
println(out);
