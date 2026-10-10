// Exemple 313 : Crible d'Ératosthène
//
// Sortie attendue :
// [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47]

func crible(n: int) -> List<int> {
    let est_premier: List<bool> = [];
    for i in range(n + 1) {
        est_premier.add(true);
    }
    est_premier[0] = false;
    est_premier[1] = false;
    let i = 2;
    while i * i <= n {
        if est_premier[i] {
            let j = i * i;
            while j <= n {
                est_premier[j] = false;
                j += i;
            }
        }
        i += 1;
    }
    let r: List<int> = [];
    for k in range(n + 1) {
        if est_premier[k] {
            r.add(k);
        }
    }
    return r;
}
println(crible(50));
