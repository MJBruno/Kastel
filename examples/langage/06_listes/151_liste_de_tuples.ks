// Exemple 151 : Liste de tuples
//
// Sortie attendue :
// a -> 1
// b -> 2
// c -> 3
// a=1
// b=2
// c=3

let paires = [("a", 1), ("b", 2), ("c", 3)];
for p in paires {
    println("{} -> {}", p[0], p[1]);
}
for (cle, val) in paires {
    println("{}={}", cle, val);
}
