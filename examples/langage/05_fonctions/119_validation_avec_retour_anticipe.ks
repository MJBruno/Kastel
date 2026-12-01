// Exemple 119 : Validation avec retour anticipé
//
// Sortie attendue :
// 2.50
// division impossible

func diviser(a: float, b: float) -> str {
    if b == 0.0 {
        return "division impossible";
    }
    return format("{:.2f}", a / b);
}
println(diviser(10.0, 4.0));
println(diviser(1.0, 0.0));
