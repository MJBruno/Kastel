// Exemple 327 : Plus longue sous-suite commune
//
// Sortie attendue :
// 4
// 4

func plsc(a: str, b: str) -> int {
    let n = a.size();
    let m = b.size();
    let t: List<List<int>> = [];
    for i in range(n + 1) {
        let ligne: List<int> = [];
        for j in range(m + 1) {
            ligne.add(0);
        }
        t.add(ligne);
    }
    for i in range(1, n + 1) {
        for j in range(1, m + 1) {
            if a[i - 1] == b[j - 1] {
                t[i][j] = t[i - 1][j - 1] + 1;
            } else {
                t[i][j] = max(t[i - 1][j], t[i][j - 1]);
            }
        }
    }
    return t[n][m];
}
println(plsc("ABCBDAB", "BDCABA"));
println(plsc("kastel", "castle"));
