// Exemple 084 : Match avec plusieurs valeurs
//
// Sortie attendue :
// week-end
// semaine

func type_jour(j) {
    match j {
        "samedi" | "dimanche" => { return "week-end"; }
        _ => { return "semaine"; }
    }
}
println(type_jour("samedi"));
println(type_jour("mardi"));
