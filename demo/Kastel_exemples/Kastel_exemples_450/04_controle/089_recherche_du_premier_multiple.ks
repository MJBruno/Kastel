// Exemple 089 : Recherche du premier multiple
//
// Sortie attendue :
// Some(102)

let trouve: Option<int> = None;
for n in range(100, 200) {
    if n % 17 == 0 {
        trouve = Some(n);
        break;
    }
}
println(trouve);
