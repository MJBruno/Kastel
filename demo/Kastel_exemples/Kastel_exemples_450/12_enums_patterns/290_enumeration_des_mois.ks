// Exemple 290 : Enumération des mois
//
// Sortie attendue :
// Saison.Hiver
// Saison.Printemps
// Saison.Ete
// Saison.Automne

enum Saison { Hiver, Printemps, Ete, Automne }
func saison(mois: int) -> Saison {
    match mois {
        12 | 1 | 2 => { return Saison.Hiver; }
        3 | 4 | 5 => { return Saison.Printemps; }
        6 | 7 | 8 => { return Saison.Ete; }
        _ => { return Saison.Automne; }
    }
}
println(saison(1));
println(saison(4));
println(saison(7));
println(saison(10));
