// Exemple 357 : std.core : pipe et repeat
//
// Sortie attendue :
// 38
// 20

import std.core;
let r = core.pipe(3, [x => x + 1, x => x * 10, x => x - 2]);
println(r);
let n = 0;
core.repeat(4, () => { n += 5; });
println(n);
