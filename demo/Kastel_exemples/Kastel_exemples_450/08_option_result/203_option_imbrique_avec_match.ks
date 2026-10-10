// Exemple 203 : Option imbriqué avec match
//
// Sortie attendue :
// 104

let valeurs = [Some(1), None, Some(3)];
let total = 0;
for v in valeurs {
    match v {
        Some(n) => { total += n; }
        None => { total += 100; }
    }
}
println(total);
