// Exemple 276 : Énumération avec méthodes
//
// Sortie attendue :
// false
// true

enum Jour { Lundi, Samedi, Dimanche,
    func est_weekend() -> bool {
        match self {
            Jour.Samedi | Jour.Dimanche => { return true; }
            _ => { return false; }
        }
    }
}
println(Jour.Lundi.est_weekend());
println(Jour.Samedi.est_weekend());
