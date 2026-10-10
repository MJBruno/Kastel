// Exemple 189 : Ok et Err
//
// Sortie attendue :
// Ok(42)
// Err(echec)
// true
// true

let a = Ok(42);
let b = Err("echec");
println(a);
println(b);
println(a.is_ok());
println(b.is_err());
