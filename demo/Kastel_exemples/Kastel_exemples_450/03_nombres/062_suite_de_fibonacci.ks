// Exemple 062 : Suite de Fibonacci
//
// Sortie attendue :
// [0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89]

func fib(n) {
    let a = 0;
    let b = 1;
    for i in range(n) {
        let t = a + b;
        a = b;
        b = t;
    }
    return a;
}
let out = [];
for i in range(12) {
    out.add(fib(i));
}
println(out);
