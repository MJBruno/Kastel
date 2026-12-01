// Exemple 152 : Liste d'enregistrements
//
// Sortie attendue :
// 96
// ["Ana", "Bob", "Cleo"]
// 2

let gens = [
    { nom: "Ana", age: 31 },
    { nom: "Bob", age: 25 },
    { nom: "Cleo", age: 40 }
];
let total = 0;
for g in gens {
    total += g.age;
}
println(total);
println(gens.map(g => g.nom));
println(gens.filter(g => g.age > 30).size());
