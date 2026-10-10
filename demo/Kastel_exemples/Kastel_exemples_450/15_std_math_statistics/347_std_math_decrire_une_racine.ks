// Exemple 347 : std.math : décrire une racine
//
// Sortie attendue :
// sqrt(16.0) = 4.0
// true

import std.math;
println(math.describe_sqrt(16.0));
println(math.describe_sqrt(2.0).size() > 0);
