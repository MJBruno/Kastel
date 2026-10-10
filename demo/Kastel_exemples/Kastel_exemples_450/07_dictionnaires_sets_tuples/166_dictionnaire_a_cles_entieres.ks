// Exemple 166 : Dictionnaire à clés entières
//
// Sortie attendue :
// {1: 1, 2: 4, 3: 9, 4: 16, 5: 25}
// 16

let carres = {};
for i in range(1, 6) {
    carres[i] = i * i;
}
println(carres);
println(carres[4]);
