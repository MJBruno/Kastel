// Exemple 434 : Analyse de texte
//
// Sortie attendue :
// mots : 8
// distincts : 5
// plus long : poisson
// plus frequent : le (3 fois)

let texte = "le chat et le chien et le poisson";
let mots = texte.split(" ");
let freq = {};
let plus_long = "";
for m in mots {
    freq[m] = freq.get_or(m, 0) + 1;
    if m.size() > plus_long.size() {
        plus_long = m;
    }
}
println("mots : {}", mots.size());
println("distincts : {}", freq.size());
println("plus long : {}", plus_long);
let meilleur = "";
let n = 0;
for m in freq {
    if freq[m] > n {
        n = freq[m];
        meilleur = m;
    }
}
println("plus frequent : {} ({} fois)", meilleur, n);
