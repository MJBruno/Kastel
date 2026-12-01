// Exemple 200 : Liste de Result
//
// Sortie attendue :
// Ok(1)
// Err(non positif : -2)
// Ok(3)
// 2 valides

func positif(n: int) -> Result<int, str> {
    if n > 0 {
        return Ok(n);
    }
    return Err("non positif : " + str(n));
}
let resultats = [1, -2, 3].map(n => positif(n));
for r in resultats {
    println(r);
}
let ok = resultats.filter(r => r.is_ok()).size();
println("{} valides", ok);
