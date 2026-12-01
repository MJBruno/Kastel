// Exemple 282 : Pattern de tuple
//
// Sortie attendue :
// origine
// Q1
// Q2
// Q3
// autre

func quadrant(p: Tuple<int, int>) -> str {
    match p {
        (0, 0) => { return "origine"; }
        (x, y) if x > 0 && y > 0 => { return "Q1"; }
        (x, y) if x < 0 && y > 0 => { return "Q2"; }
        (x, y) if x < 0 && y < 0 => { return "Q3"; }
        (x, y) => { return "autre"; }
    }
}
println(quadrant((0, 0)));
println(quadrant((3, 4)));
println(quadrant((-1, 5)));
println(quadrant((-2, -2)));
println(quadrant((4, -4)));
