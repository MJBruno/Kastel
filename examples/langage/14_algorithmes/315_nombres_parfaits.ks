// Exemple 315 : Nombres parfaits
//
// Sortie attendue :
// [6, 28, 496]

func est_parfait(n: int) -> bool {
    let s = 0;
    for d in range(1, n) {
        if n % d == 0 {
            s += d;
        }
    }
    return s == n;
}
let out = [];
for n in range(2, 500) {
    if est_parfait(n) {
        out.add(n);
    }
}
println(out);
