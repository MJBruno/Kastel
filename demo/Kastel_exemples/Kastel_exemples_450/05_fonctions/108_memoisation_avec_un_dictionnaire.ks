// Exemple 108 : Mémoïsation avec un dictionnaire
//
// Sortie attendue :
// 832040
// 12586269025
// 49

let memo = {};
func fib(n: int) -> int {
    if n < 2 {
        return n;
    }
    if memo.contains(str(n)) {
        return memo.get(str(n));
    }
    let r = fib(n - 1) + fib(n - 2);
    memo.set(str(n), r);
    return r;
}
println(fib(30));
println(fib(50));
println(memo.size());
