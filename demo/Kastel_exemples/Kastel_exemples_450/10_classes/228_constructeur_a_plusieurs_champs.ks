// Exemple 228 : Constructeur à plusieurs champs
//
// Sortie attendue :
// (4, 6)

class Point {
    let x: int = 0;
    let y: int = 0;
    func initialize(x: int, y: int) {
        self.x = x;
        self.y = y;
    }
    func deplacer(dx: int, dy: int) {
        self.x += dx;
        self.y += dy;
    }
    func decrire() -> str {
        return format("({}, {})", self.x, self.y);
    }
}
let p = new Point(1, 2);
p.deplacer(3, 4);
println(p.decrire());
