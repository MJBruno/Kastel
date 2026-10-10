// Exemple 246 : Surcharge de l'addition
//
// Sortie attendue :
// (1.5, 2.5)
// (0.5, 1.5)

import std.ops { Add, Sub };
class Vecteur : Add, Sub {
    let x: float = 0.0;
    let y: float = 0.0;
    func initialize(x: float, y: float) {
        self.x = x;
        self.y = y;
    }
    func add(autre: Vecteur) -> Vecteur {
        return new Vecteur(self.x + autre.x, self.y + autre.y);
    }
    func sub(autre: Vecteur) -> Vecteur {
        return new Vecteur(self.x - autre.x, self.y - autre.y);
    }
    func decrire() -> str {
        return format("({}, {})", self.x, self.y);
    }
}
let a = new Vecteur(1.0, 2.0);
let b = new Vecteur(0.5, 0.5);
println((a + b).decrire());
println((a - b).decrire());
