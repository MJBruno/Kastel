// Exemple 022 : Portée des variables
//
// Sortie attendue :
// interieur : 2
// exterieur : 1

let x = 1;
{
    let x = 2;
    println("interieur : {}", x);
}
println("exterieur : {}", x);
