// Exemple 424 : Pipeline en deux étapes
//
// Sortie attendue :
// 55

let brut = channel<int>();
let carres = channel<int>();
func source() {
    for i in range(1, 6) {
        brut.send(i);
    }
}
func elever() {
    for i in range(5) {
        let v = brut.recv();
        carres.send(v * v);
    }
}
spawn(source);
spawn(elever);
let total = 0;
for i in range(5) {
    total += carres.recv();
}
println(total);
