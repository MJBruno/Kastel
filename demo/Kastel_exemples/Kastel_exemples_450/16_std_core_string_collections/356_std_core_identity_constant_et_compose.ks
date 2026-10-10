// Exemple 356 : std.core : identity, constant et compose
//
// Sortie attendue :
// 7
// 5
// 21

import std.core { identity, constant, compose };
println(identity(7));
let toujours5 = constant(5);
println(toujours5());
func inc(n: int) -> int { return n + 1; }
func dbl(n: int) -> int { return n * 2; }
let f = compose(inc, dbl);
println(f(10));
