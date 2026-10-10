// Exemple 439 : Plus court chemin dans un labyrinthe
//
// Sortie attendue :
// 6
// -1

func plus_court(grille: List<str>) -> int {
    let h = grille.size();
    let l = grille[0].size();
    let dist = {};
    let file = [(0, 0)];
    dist["0,0"] = 0;
    while !file.is_empty() {
        let p = file.remove_at(0);
        let i = p[0];
        let j = p[1];
        let d = dist[str(i) + "," + str(j)];
        if i == h - 1 && j == l - 1 {
            return d;
        }
        for dir in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let a = i + dir[0];
            let b = j + dir[1];
            if a >= 0 && a < h && b >= 0 && b < l && grille[a][b] != "#" {
                let cle = str(a) + "," + str(b);
                if !dist.contains(cle) {
                    dist[cle] = d + 1;
                    file.add((a, b));
                }
            }
        }
    }
    return -1;
}
println(plus_court(["..#.", ".##.", "....", "#..."]));
println(plus_court([".#.", "###", "..."]));
