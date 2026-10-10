// Exemple 450 : Compter des mots en parallèle
//
// Sortie attendue :
// {"a": 3, "b": 2, "c": 3}

func compter(ligne: str) -> Dict<str, int> {
    let d = {};
    for m in ligne.split(" ") {
        d[m] = d.get_or(m, 0) + 1;
    }
    return d;
}
let lignes = ["a b a", "b c", "a c c"];
let taches = lignes.map(l => spawn(compter, l));
let total = {};
for t in taches {
    let partiel = t.join();
    for m in partiel {
        total[m] = total.get_or(m, 0) + partiel[m];
    }
}
println(total);
