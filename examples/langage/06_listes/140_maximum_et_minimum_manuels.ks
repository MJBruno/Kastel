// Exemple 140 : Maximum et minimum manuels
//
// Sortie attendue :
// min = 7, max = 91

let l = [34, 7, 91, 15, 62];
let plus_grand = l[0];
let plus_petit = l[0];
for x in l {
    if x > plus_grand {
        plus_grand = x;
    }
    if x < plus_petit {
        plus_petit = x;
    }
}
println("min = {}, max = {}", plus_petit, plus_grand);
