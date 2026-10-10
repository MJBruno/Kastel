// Exemple 380 : std.ops : arithmétique sur des fractions
//
// Sortie attendue :
// 5/6
// 1/6
// true

import std.ops { Add, Mul, Eq };
class Fraction : Add, Mul, Eq {
    let num: int = 0;
    let den: int = 1;
    func initialize(n: int, d: int) {
        self.num = n;
        self.den = d;
    }
    func add(o: Fraction) -> Fraction {
        return new Fraction(self.num * o.den + o.num * self.den, self.den * o.den);
    }
    func mul(o: Fraction) -> Fraction {
        return new Fraction(self.num * o.num, self.den * o.den);
    }
    func equals(o: Fraction) -> bool {
        return self.num * o.den == o.num * self.den;
    }
    func texte() -> str {
        return str(self.num) + "/" + str(self.den);
    }
}
let a = new Fraction(1, 2);
let b = new Fraction(1, 3);
println((a + b).texte());
println((a * b).texte());
println(new Fraction(2, 4) == a);
