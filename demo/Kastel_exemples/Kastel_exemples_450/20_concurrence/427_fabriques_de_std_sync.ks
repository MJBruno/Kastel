// Exemple 427 : Fabriques de std.sync
//
// Sortie attendue :
// verrou pris
// semaphore ok

import std.sync.mutex;
import std.sync.semaphore;
let m = mutex.create();
m.lock();
println("verrou pris");
m.unlock();
let s = semaphore.create(1);
s.acquire();
s.release();
println("semaphore ok");
