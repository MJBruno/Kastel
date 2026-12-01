// Exemple 184 : Some et None
//
// Sortie attendue :
// Some(5)
// None
// true
// true

let a = Some(5);
let b: Option<int> = None;
println(a);
println(b);
println(a.is_some());
println(b.is_none());
