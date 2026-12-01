// Exemple 099 : Tours de Hanoï
//
// Sortie attendue :
// 7
// 1023

func hanoi(n: int, de: str, vers: str, aux: str) -> int {
    if n == 0 {
        return 0;
    }
    let a = hanoi(n - 1, de, aux, vers);
    let b = hanoi(n - 1, aux, vers, de);
    return a + 1 + b;
}
println(hanoi(3, "A", "C", "B"));
println(hanoi(10, "A", "C", "B"));
