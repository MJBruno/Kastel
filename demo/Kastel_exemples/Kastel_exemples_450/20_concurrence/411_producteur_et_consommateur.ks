// Exemple 411 : Producteur et consommateur
//
// Sortie attendue :
// 55

let ch = channel<int>();
func produire(n: int) {
    for i in range(1, n + 1) {
        ch.send(i);
    }
}
func consommer(n: int) -> int {
    let total = 0;
    for i in range(n) {
        total += ch.recv();
    }
    return total;
}
let p = spawn(produire, 10);
let c = spawn(consommer, 10);
p.join();
println(c.join());
