// Exemple 112 : Curryfication
//
// Sortie attendue :
// 24
// 42

func multiplier(a) {
    return func(b) {
        return func(c) {
            return a * b * c;
        };
    };
}
println(multiplier(2)(3)(4));
let double = multiplier(2)(1);
println(double(21));
