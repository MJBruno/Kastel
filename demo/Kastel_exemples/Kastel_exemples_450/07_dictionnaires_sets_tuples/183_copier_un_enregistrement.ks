// Exemple 183 : Copier un enregistrement
//
// Sortie attendue :
// {v: 1}
// {v: 2}

let a = { v: 1 };
let b = a.copy();
b.v = 2;
println(a);
println(b);
