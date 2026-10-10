// Exemple 250 : Constantes de classe
//
// Sortie attendue :
// 12.566
// 3.14159

class Cercle {
    static let PI: float = 3.14159;
    let rayon: float = 0.0;
    func initialize(r: float) {
        self.rayon = r;
    }
    func aire() -> float {
        return Cercle.PI * self.rayon * self.rayon;
    }
}
println("{:.3f}", new Cercle(2.0).aire());
println(Cercle.PI);
