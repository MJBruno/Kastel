// Exemple 193 : Transformer un Result
//
// Sortie attendue :
// Ok(6)
// Err(e)
// Err(E)
// Ok(15)

let r = Ok(5);
println(r.map(x => x + 1));
println(Err("e").map(x => x + 1));
println(Err("e").map_err(m => m.upper()));
println(r.and_then(x => Ok(x * 3)));
