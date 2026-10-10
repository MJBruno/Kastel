// Exemple 410 : Un canal entre deux tâches
//
// Sortie attendue :
// 10
// 20
// 30

let ch = channel<int>();
func producteur() {
    for i in range(1, 4) {
        ch.send(i * 10);
    }
}
let t = spawn(producteur);
println(ch.recv());
println(ch.recv());
println(ch.recv());
t.join();
