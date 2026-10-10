// Exemple 440 : Bibliothèque de formes
//
// Sortie attendue :
// aire totale : 30.142

interface Forme {
    func aire() -> float;
}
class Rectangle : Forme {
    let l: float = 0.0;
    let h: float = 0.0;
    func initialize(l: float, h: float) { self.l = l; self.h = h; }
    func aire() -> float { return self.l * self.h; }
}
class Triangle : Forme {
    let b: float = 0.0;
    let h: float = 0.0;
    func initialize(b: float, h: float) { self.b = b; self.h = h; }
    func aire() -> float { return self.b * self.h / 2.0; }
}
class Disque : Forme {
    let r: float = 0.0;
    func initialize(r: float) { self.r = r; }
    func aire() -> float { return 3.14159 * self.r * self.r; }
}
let formes: List<Forme> = [];
formes.add(new Rectangle(3.0, 4.0));
formes.add(new Triangle(6.0, 5.0));
formes.add(new Disque(1.0));
let total = 0.0;
for f in formes {
    total += f.aire();
}
println("aire totale : {:.3f}", total);
