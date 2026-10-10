// Exemple 190 : Extraire un Result
//
// Sortie attendue :
// 7
// mauvais
// 7
// 0

let a = Ok(7);
let b = Err("mauvais");
println(a.unwrap());
println(b.unwrap_err());
println(a.unwrap_or(0));
println(b.unwrap_or(0));
