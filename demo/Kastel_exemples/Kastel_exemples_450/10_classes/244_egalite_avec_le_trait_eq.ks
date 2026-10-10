// Exemple 244 : Égalité avec le trait Eq
//
// Sortie attendue :
// true
// false
// true

import std.ops { Eq };
class Couleur : Eq {
    let r: int = 0;
    let g: int = 0;
    let b: int = 0;
    func initialize(r: int, g: int, b: int) {
        self.r = r;
        self.g = g;
        self.b = b;
    }
    func equals(autre: Couleur) -> bool {
        return self.r == autre.r && self.g == autre.g && self.b == autre.b;
    }
}
let a = new Couleur(255, 0, 0);
let b = new Couleur(255, 0, 0);
let c = new Couleur(0, 0, 255);
println(a == b);
println(a == c);
println(a != c);
