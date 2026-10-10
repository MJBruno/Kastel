// Exemple 270 : Hiérarchie par interfaces et composition
//
// Sortie attendue :
// 180

interface Vehicule {
    func vitesse_max() -> int;
}
class Moteur {
    let puissance: int = 0;
    func initialize(p: int) { self.puissance = p; }
}
class Voiture : Vehicule {
    private let moteur: Moteur = new Moteur(0);
    func initialize(m: Moteur) { self.moteur = m; }
    func vitesse_max() -> int { return self.moteur.puissance * 2; }
}
let v = new Voiture(new Moteur(90));
println(v.vitesse_max());
