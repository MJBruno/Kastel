// Exemple 368 : std.collections : zip et flat_map
//
// Sortie attendue :
// [(1, "a"), (2, "b"), (3, "c")]
// [(1, "x")]
// [1, 10, 2, 20, 3, 30]

import std.collections;
println(collections.zip([1, 2, 3], ["a", "b", "c"]));
println(collections.zip([1, 2, 3], ["x"]));
func doubler(n: int) -> List<int> { return [n, n * 10]; }
println(collections.flat_map([1, 2, 3], doubler));
