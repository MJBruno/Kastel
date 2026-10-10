// Exemple 194 : Convertir Result et Option
//
// Sortie attendue :
// Some(3)
// None
// Some(x)
// Ok(3)
// Err(manque)

println(Ok(3).ok());
println(Err("x").ok());
println(Err("x").err());
let vide: Option<int> = None;
println(Some(3).ok_or("manque"));
println(vide.ok_or("manque"));
