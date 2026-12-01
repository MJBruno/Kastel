// Exemple 248 : Accès par indice avec Index
//
// Sortie attendue :
// 9
// 25

import std.ops { Index };
class Grille : Index<int, int> {
    private let cases: List<int> = [];
    func initialize(n: int) {
        for i in range(n) {
            self.cases.add(i * i);
        }
    }
    func index(i: int) -> int {
        return self.cases[i];
    }
}
let g = new Grille(6);
println(g[3]);
println(g[5]);
