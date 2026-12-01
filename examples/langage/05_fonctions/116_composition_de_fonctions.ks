// Exemple 116 : Composition de fonctions
//
// Sortie attendue :
// 11
// 12

func composer(f, g) {
    return x => f(g(x));
}
let inc = x => x + 1;
let dbl = x => x * 2;
println(composer(inc, dbl)(5));
println(composer(dbl, inc)(5));
