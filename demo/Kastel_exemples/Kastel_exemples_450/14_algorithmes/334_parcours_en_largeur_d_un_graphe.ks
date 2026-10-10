// Exemple 334 : Parcours en largeur d'un graphe
//
// Sortie attendue :
// ["A", "B", "C", "D", "E", "F"]

let graphe = {
    "A": ["B", "C"],
    "B": ["D"],
    "C": ["D", "E"],
    "D": ["F"],
    "E": ["F"],
    "F": []
};
func bfs(depart: str) -> List<str> {
    let visites: List<str> = [depart];
    let file: List<str> = [depart];
    while !file.is_empty() {
        let s = file.remove_at(0);
        for v in graphe[s] {
            if !visites.contains(v) {
                visites.add(v);
                file.add(v);
            }
        }
    }
    return visites;
}
println(bfs("A"));
