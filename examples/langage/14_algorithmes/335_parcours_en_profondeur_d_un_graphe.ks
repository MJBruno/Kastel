// Exemple 335 : Parcours en profondeur d'un graphe
//
// Sortie attendue :
// ["A", "B", "D", "C", "E"]

let graphe = {
    "A": ["B", "C"],
    "B": ["D"],
    "C": ["E"],
    "D": [],
    "E": []
};
func dfs(s: str, visites: List<str>) {
    visites.add(s);
    for v in graphe[s] {
        if !visites.contains(v) {
            dfs(v, visites);
        }
    }
}
let out: List<str> = [];
dfs("A", out);
println(out);
