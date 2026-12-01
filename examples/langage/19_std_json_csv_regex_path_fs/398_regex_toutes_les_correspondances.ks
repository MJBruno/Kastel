// Exemple 398 : Regex : toutes les correspondances
//
// Sortie attendue :
// 3
// un @ 0
// deux @ 3
// quatre @ 10

import std.regex;
let tous = regex.find_all("[a-z]+", "un deux 3 quatre").unwrap();
println(tous.size());
for m in tous {
    println("{} @ {}", m.text, m.start);
}
