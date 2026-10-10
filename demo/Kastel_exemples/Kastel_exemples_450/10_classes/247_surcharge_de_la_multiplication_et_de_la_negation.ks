// Exemple 247 : Surcharge de la multiplication et de la négation
//
// Sortie attendue :
// -1.0 + 0.0i
// -0.0 + -1.0i

import std.ops { Mul, Neg };
class Complexe : Mul, Neg {
    let re: float = 0.0;
    let im: float = 0.0;
    func initialize(re: float, im: float) {
        self.re = re;
        self.im = im;
    }
    func mul(o: Complexe) -> Complexe {
        return new Complexe(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re);
    }
    func neg() -> Complexe {
        return new Complexe(-self.re, -self.im);
    }
    func decrire() -> str {
        return format("{} + {}i", self.re, self.im);
    }
}
let i = new Complexe(0.0, 1.0);
println((i * i).decrire());
println((-i).decrire());
