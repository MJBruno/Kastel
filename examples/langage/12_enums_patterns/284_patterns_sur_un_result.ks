// Exemple 284 : Patterns sur un Result
//
// Sortie attendue :
// zero
// negatif
// positif 12
// erreur x

func analyser(r: Result<int, str>) -> str {
    match r {
        Ok(0) => { return "zero"; }
        Ok(n) if n < 0 => { return "negatif"; }
        Ok(n) => { return "positif " + str(n); }
        Err(m) => { return "erreur " + m; }
    }
}
println(analyser(Ok(0)));
println(analyser(Ok(-4)));
println(analyser(Ok(12)));
println(analyser(Err("x")));
