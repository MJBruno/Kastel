// Exemple 181 : Type alias pour un enregistrement
//
// Sortie attendue :
// 25

type Point = { x: int, y: int };
func distance2(a: Point, b: Point) -> int {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    return dx * dx + dy * dy;
}
let p: Point = { x: 0, y: 0 };
let q: Point = { x: 3, y: 4 };
println(distance2(p, q));
