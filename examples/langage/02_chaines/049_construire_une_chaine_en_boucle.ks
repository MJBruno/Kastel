// Exemple 049 : Construire une chaîne en boucle
//
// Sortie attendue :
// 1,2,3,4,5

let s = "";
for i in range(1, 6) {
    s = s + str(i);
    if i < 5 {
        s = s + ",";
    }
}
println(s);
