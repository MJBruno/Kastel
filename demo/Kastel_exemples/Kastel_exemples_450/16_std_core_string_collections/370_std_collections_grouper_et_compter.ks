// Exemple 370 : std.collections : grouper et compter
//
// Sortie attendue :
// {"impair": [1, 3, 5], "pair": [2, 4]}
// {"a": 3, "b": 1, "c": 1}

import std.collections;
func parite(n: int) -> str { return n % 2 == 0 ? "pair" : "impair"; }
let g = collections.group_by([1, 2, 3, 4, 5], parite);
println(g);
println(collections.count_by(["a", "b", "a", "c", "a"]));
