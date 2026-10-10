// Exemple 302 : Parcours manuel avec while
//
// Sortie attendue :
// 5

let it = [3, 1, 4, 1, 5].iter();
let maxi = it.next();
while it.has_next() {
    let x = it.next();
    if x > maxi {
        maxi = x;
    }
}
println(maxi);
