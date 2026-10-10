// Exemple 120 : Fonction d'Ackermann
//
// Sortie attendue :
// 9
// 61

func ack(m: int, n: int) -> int {
    if m == 0 {
        return n + 1;
    }
    if n == 0 {
        return ack(m - 1, 1);
    }
    return ack(m - 1, ack(m, n - 1));
}
println(ack(2, 3));
println(ack(3, 3));
