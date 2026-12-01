// Exemple 252 : Une interface simple
//
// Sortie attendue :
// cercle : 3.14
// carre : 9.00

interface Forme {
    func aire() -> float;
    func nom() -> str;
}
class Cercle : Forme {
    let r: float = 0.0;
    func initialize(r: float) { self.r = r; }
    func aire() -> float { return 3.14159 * self.r * self.r; }
    func nom() -> str { return "cercle"; }
}
class Carre : Forme {
    let c: float = 0.0;
    func initialize(c: float) { self.c = c; }
    func aire() -> float { return self.c * self.c; }
    func nom() -> str { return "carre"; }
}
let formes: List<Forme> = [];
formes.add(new Cercle(1.0));
formes.add(new Carre(3.0));
for f in formes {
    println("{} : {:.2f}", f.nom(), f.aire());
}
