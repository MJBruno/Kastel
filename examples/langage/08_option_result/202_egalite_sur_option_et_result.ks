// Exemple 202 : Égalité sur Option et Result
//
// Sortie attendue :
// true
// false
// false
// true
// false

println(Some(1) == Some(1));
println(Some(1) == Some(2));
println(Some(1) == None);
println(Ok(1) == Ok(1));
println(Err("a") == Err("b"));
