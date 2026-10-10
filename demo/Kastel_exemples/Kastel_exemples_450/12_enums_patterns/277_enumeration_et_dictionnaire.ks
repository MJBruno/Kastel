// Exemple 277 : Énumération et dictionnaire
//
// Sortie attendue :
// 2

enum Niveau { Bas, Moyen, Haut }
let valeurs = { "a": Niveau.Haut, "b": Niveau.Bas, "c": Niveau.Haut };
let hauts = 0;
for k in valeurs {
    if valeurs[k] == Niveau.Haut {
        hauts += 1;
    }
}
println(hauts);
