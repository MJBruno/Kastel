// Exemple 180 : Modifier un enregistrement
//
// Sortie attendue :
// {x: 10, y: 7}
// ["x", "y"]
// [10, 7]

let p = { x: 1, y: 2 };
p.x = 10;
p.y += 5;
println(p);
println(p.keys());
println(p.values());
