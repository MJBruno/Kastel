// Exemple 405 : Tâche avec arguments
//
// Sortie attendue :
// 4096

func puissance(base: int, exp: int) -> int {
    return pow(base, exp);
}
let t = spawn(puissance, 2, 12);
println(t.join());
