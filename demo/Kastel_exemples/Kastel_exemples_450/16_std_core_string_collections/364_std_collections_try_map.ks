// Exemple 364 : std.collections : try_map
//
// Sortie attendue :
// Ok([10, 20, 30])
// Err(non positif : -2)

import std.collections;
func positif(n: int) -> Result<int, str> {
    if n > 0 {
        return Ok(n * 10);
    }
    return Err("non positif : " + str(n));
}
println(collections.try_map([1, 2, 3], positif));
println(collections.try_map([1, -2, 3], positif));
