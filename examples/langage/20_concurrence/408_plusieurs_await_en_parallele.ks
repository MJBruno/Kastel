// Exemple 408 : Plusieurs await en parallèle
//
// Sortie attendue :
// 18

async func triple(n: int) -> int {
    return n * 3;
}
let a = triple(1);
let b = triple(2);
let c = triple(3);
println(await a + await b + await c);
