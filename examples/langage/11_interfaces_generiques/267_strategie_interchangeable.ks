// Exemple 267 : Stratégie interchangeable
//
// Sortie attendue :
// 200.0
// 150.0

interface Remise {
    func appliquer(prix: float) -> float;
}
class Aucune : Remise {
    func appliquer(prix: float) -> float { return prix; }
}
class Pourcentage : Remise {
    let taux: float = 0.0;
    func initialize(t: float) { self.taux = t; }
    func appliquer(prix: float) -> float { return prix * (1.0 - self.taux); }
}
func total(prix: float, r: Remise) -> float {
    return r.appliquer(prix);
}
println(total(200.0, new Aucune()));
println(total(200.0, new Pourcentage(0.25)));
