// Exemple 432 : Jeu de la vie : une génération
//
// Sortie attendue :
// .....
// ..#..
// ..#..
// ..#..
// .....
// --
// .....
// .....
// .###.
// .....
// .....

func voisins(g: List<List<int>>, i: int, j: int) -> int {
    let n = 0;
    for di in range(-1, 2) {
        for dj in range(-1, 2) {
            if di == 0 && dj == 0 {
                continue;
            }
            let a = i + di;
            let b = j + dj;
            if a >= 0 && a < g.size() && b >= 0 && b < g[0].size() {
                n += g[a][b];
            }
        }
    }
    return n;
}

func suivante(g: List<List<int>>) -> List<List<int>> {
    let r: List<List<int>> = [];
    for i in range(g.size()) {
        let ligne: List<int> = [];
        for j in range(g[0].size()) {
            let v = voisins(g, i, j);
            if g[i][j] == 1 && (v == 2 || v == 3) {
                ligne.add(1);
            } else if g[i][j] == 0 && v == 3 {
                ligne.add(1);
            } else {
                ligne.add(0);
            }
        }
        r.add(ligne);
    }
    return r;
}

func afficher(g: List<List<int>>) {
    for l in g {
        println(l.map(c => c == 1 ? "#" : ".").join(""));
    }
}
let g = [[0, 0, 0, 0, 0], [0, 0, 1, 0, 0], [0, 0, 1, 0, 0], [0, 0, 1, 0, 0], [0, 0, 0, 0, 0]];
afficher(g);
println("--");
afficher(suivante(g));
