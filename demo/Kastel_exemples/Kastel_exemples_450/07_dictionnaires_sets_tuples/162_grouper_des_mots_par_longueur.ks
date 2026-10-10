// Exemple 162 : Grouper des mots par longueur
//
// Sortie attendue :
// {"2": ["un", "il"], "4": ["chat"], "5": ["chien"], "3": ["ami"]}

let mots = ["un", "chat", "il", "chien", "ami"];
let groupes = {};
for m in mots {
    let k = str(m.size());
    if !groupes.contains(k) {
        groupes[k] = [];
    }
    groupes[k].add(m);
}
println(groupes);
