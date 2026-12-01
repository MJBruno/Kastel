// Exemple 322 : Produit de matrices
//
// Sortie attendue :
// [[19, 22], [43, 50]]

func produit(a: List<List<int>>, b: List<List<int>>) -> List<List<int>> {
    let n = a.size();
    let m = b[0].size();
    let p = b.size();
    let r: List<List<int>> = [];
    for i in range(n) {
        let ligne: List<int> = [];
        for j in range(m) {
            let s = 0;
            for k in range(p) {
                s += a[i][k] * b[k][j];
            }
            ligne.add(s);
        }
        r.add(ligne);
    }
    return r;
}
println(produit([[1, 2], [3, 4]], [[5, 6], [7, 8]]));
