// Exemple 418 : Sémaphore
//
// Sortie attendue :
// jamais plus de 2 en meme temps

let s = semaphore(2);
let actifs = 0;
let maxi = 0;
func tache(n: int) {
    s.acquire();
    actifs += 1;
    if actifs > maxi {
        maxi = actifs;
    }
    sleep(10);
    actifs -= 1;
    s.release();
}
let ts = [];
for i in range(5) {
    ts.add(spawn(tache, i));
}
for t in ts {
    t.join();
}
println("jamais plus de {} en meme temps", maxi);
