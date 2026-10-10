// Exemple 442 : Convertisseur de devises
//
// Sortie attendue :
// 110.00
// 58.82
// Err(devise inconnue : JPY)

let taux = { "EUR": 1.0, "USD": 1.1, "GBP": 0.85 };
func convertir(montant: float, de: str, vers: str) -> Result<float, str> {
    if !taux.contains(de) {
        return Err("devise inconnue : " + de);
    }
    if !taux.contains(vers) {
        return Err("devise inconnue : " + vers);
    }
    return Ok(montant / taux[de] * taux[vers]);
}
println("{:.2f}", convertir(100.0, "EUR", "USD").unwrap());
println("{:.2f}", convertir(50.0, "GBP", "EUR").unwrap());
println(convertir(10.0, "EUR", "JPY"));
