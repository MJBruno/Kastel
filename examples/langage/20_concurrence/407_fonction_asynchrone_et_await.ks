// Exemple 407 : Fonction asynchrone et await
//
// Sortie attendue :
// 13

async func addition(a: int, b: int) -> int {
    return a + b;
}
async func main() -> int {
    let x = await addition(1, 2);
    let y = await addition(x, 10);
    return y;
}
println(await main());
