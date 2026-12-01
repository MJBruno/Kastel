// Exemple 245 : Comparaison avec le trait Ord
//
// Sortie attendue :
// true
// false
// true

import std.ops { Ord };
class Version : Ord {
    let majeure: int = 0;
    let mineure: int = 0;
    func initialize(a: int, b: int) {
        self.majeure = a;
        self.mineure = b;
    }
    func compare(autre: Version) -> int {
        if self.majeure != autre.majeure {
            return self.majeure - autre.majeure;
        }
        return self.mineure - autre.mineure;
    }
}
let v1 = new Version(1, 4);
let v2 = new Version(2, 0);
println(v1 < v2);
println(v1 >= v2);
println(v2 > v1);
