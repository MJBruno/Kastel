// Exemple 176 : Déstructurer un tuple dans un match
//
// Sortie attendue :
// point 3 4

let point = (3, 4);
match point {
    (0, 0) => println("origine"),
    (x, 0) => println("sur l'axe x : {}", x),
    (x, y) => println("point {} {}", x, y),
}
