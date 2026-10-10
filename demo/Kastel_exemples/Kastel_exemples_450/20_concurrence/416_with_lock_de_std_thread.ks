// Exemple 416 : with_lock de std.thread
//
// Sortie attendue :
// 30

from std.thread import spawn_task, join_task, with_lock;
let m = mutex();
let total = 0;
func ajouter(n: int) -> int {
    return with_lock(m, () => {
        total += n;
        return total;
    });
}
let a = spawn_task(ajouter, 10);
let b = spawn_task(ajouter, 20);
join_task(a);
join_task(b);
println(total);
