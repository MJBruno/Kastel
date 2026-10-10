// Exemple 242 : Rectangle et carré par composition
//
// Sortie attendue :
// 12.0
// 14.0
// 25.0

class Rectangle {
    let l: float = 0.0;
    let h: float = 0.0;
    func initialize(l: float, h: float) {
        self.l = l;
        self.h = h;
    }
    func aire() -> float { return self.l * self.h; }
    func perimetre() -> float { return 2.0 * (self.l + self.h); }
}
class Carre {
    private let base: dynamic = None;
    func initialize(c: float) {
        self.base = new Rectangle(c, c);
    }
    func aire() -> float { return self.base.aire(); }
}
println(new Rectangle(3.0, 4.0).aire());
println(new Rectangle(3.0, 4.0).perimetre());
println(new Carre(5.0).aire());
