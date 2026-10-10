// Exemple 191 : Match sur un Result
//
// Sortie attendue :
// ok : 1
// erreur : boom

func traiter(r: Result<int, str>) {
    match r {
        Ok(v) => println("ok : {}", v),
        Err(m) => println("erreur : {}", m),
    }
}
traiter(Ok(1));
traiter(Err("boom"));
