// Exemple 425 : Réserve de travailleurs
//
// Sortie attendue :
// 210

let jobs = channel<int>();
let resultats = channel<int>();
func travailleur() {
    while true {
        let j = jobs.recv();
        if j < 0 {
            break;
        }
        resultats.send(j * 10);
    }
}
let w1 = spawn(travailleur);
let w2 = spawn(travailleur);
for j in range(1, 7) {
    jobs.send(j);
}
jobs.send(-1);
jobs.send(-1);
let somme = 0;
for i in range(6) {
    somme += resultats.recv();
}
w1.join();
w2.join();
println(somme);
