// Exemple 431 : Morpion : détecter un gagnant
//
// Sortie attendue :
// X
// O
// X
// personne

func gagnant(g: List<str>) -> str {
    let lignes = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
    for l in lignes {
        if g[l[0]] != " " && g[l[0]] == g[l[1]] && g[l[1]] == g[l[2]] {
            return g[l[0]];
        }
    }
    return "personne";
}
println(gagnant(["X", "X", "X", " ", "O", "O", " ", " ", " "]));
println(gagnant(["X", "O", "X", "O", "O", "X", "X", "O", "O"]));
println(gagnant(["X", "O", " ", " ", "X", "O", " ", " ", "X"]));
println(gagnant([" ", " ", " ", " ", " ", " ", " ", " ", " "]));
