// Exemple 185 : Extraire la valeur d'un Option
//
// Sortie attendue :
// 10
// 10
// -1
// 10

let a = Some(10);
let vide: Option<int> = None;
println(a.unwrap());
println(a.unwrap_or(0));
println(vide.unwrap_or(-1));
println(a.expect("valeur attendue"));
