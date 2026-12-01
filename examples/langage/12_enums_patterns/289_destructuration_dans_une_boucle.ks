// Exemple 289 : Déstructuration dans une boucle
//
// Sortie attendue :
// Ana : 3200
// Bob : 2800
// Cleo : 4100
// masse salariale : 10100

let employes = [("Ana", 3200), ("Bob", 2800), ("Cleo", 4100)];
let masse = 0;
for (nom, salaire) in employes {
    println("{} : {}", nom, salaire);
    masse += salaire;
}
println("masse salariale : {}", masse);
