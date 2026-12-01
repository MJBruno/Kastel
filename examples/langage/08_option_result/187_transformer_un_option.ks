// Exemple 187 : Transformer un Option
//
// Sortie attendue :
// Some(40)
// None
// Some(4)
// None

let a = Some(4);
let vide: Option<int> = None;
println(a.map(x => x * 10));
println(vide.map(x => x * 10));
println(a.and_then(x => x > 3 ? Some(x) : None));
println(a.and_then(x => x > 9 ? Some(x) : None));
