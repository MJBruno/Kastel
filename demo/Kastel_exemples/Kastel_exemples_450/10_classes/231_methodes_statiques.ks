// Exemple 231 : Méthodes statiques
//
// Sortie attendue :
// 42
// 9

class Maths {
    static func double(n: int) -> int {
        return n * 2;
    }
    static func max3(a: int, b: int, c: int) -> int {
        let m = a;
        if b > m { m = b; }
        if c > m { m = c; }
        return m;
    }
}
println(Maths.double(21));
println(Maths.max3(4, 9, 2));
