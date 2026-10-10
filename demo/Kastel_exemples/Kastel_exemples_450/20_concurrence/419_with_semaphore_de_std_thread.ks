// Exemple 419 : with_semaphore de std.thread
//
// Sortie attendue :
// 1
// 2
// ["a", "b"]

from std.thread import with_semaphore, spawn_task, join_task;
let s = semaphore(1);
let journal = [];
func section(nom: str) -> int {
    return with_semaphore(s, () => {
        journal.add(nom);
        return journal.size();
    });
}
let a = spawn_task(section, "a");
println(join_task(a));
let b = spawn_task(section, "b");
println(join_task(b));
println(journal);
