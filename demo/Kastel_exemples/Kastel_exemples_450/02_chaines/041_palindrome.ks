// Exemple 041 : Palindrome
//
// Sortie attendue :
// true
// false

func est_palindrome(s) {
    return s == s.reverse();
}
println(est_palindrome("radar"));
println(est_palindrome("kastel"));
