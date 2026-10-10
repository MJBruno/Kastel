// Exemple 085 : Match avec garde
//
// Sortie attendue :
// negatif
// zero
// positif

func signe(n) {
    match n {
        x if x < 0 => { return "negatif"; }
        0 => { return "zero"; }
        _ => { return "positif"; }
    }
}
println(signe(-4));
println(signe(0));
println(signe(9));
