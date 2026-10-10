// Exemple 132 : Copie indépendante
//
// Sortie attendue :
// [1, 2, 3]
// [1, 2, 3, 4]
// [1, 2, 3, 99]

let a = [1, 2, 3];
let b = a.copy();
b.add(4);
println(a);
println(b);
let c = a;
c.add(99);
println(a);
