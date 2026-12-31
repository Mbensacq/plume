//! Nombres dictés écrits en chiffres : « deux mille treize » → « 2013 »,
//! « trente pour cent » → « 30 % ».
//!
//! Parakeet les écrit souvent en toutes lettres. Comme le veut l'usage, les
//! petits nombres (jusqu'à seize) restent en lettres, de même que « cent » et
//! « mille » seuls (« mille mercis »).

/// Un nombre reconnu à partir d'un mot du texte.
struct Found {
    value: u32,
    /// Nombre de mots du texte utilisés.
    len: usize,
    /// « 06 » : zéro suivi d'un chiffre (numéros de téléphone).
    leading_zero: bool,
}

/// Mot sans ponctuation finale, en minuscules, et sa ponctuation finale.
fn split_word(word: &str) -> (String, &str) {
    let core = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    (core.to_lowercase(), &word[core.len()..])
}

fn unit(w: &str) -> Option<u32> {
    let names = ["un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf"];
    if w == "une" { Some(1) } else { names.iter().position(|n| *n == w).map(|i| i as u32 + 1) }
}

fn teen(w: &str) -> Option<u32> {
    ["dix", "onze", "douze", "treize", "quatorze", "quinze", "seize"]
        .iter()
        .position(|n| *n == w)
        .map(|i| i as u32 + 10)
}

fn ten(w: &str) -> Option<u32> {
    Some(match w {
        "vingt" => 20,
        "trente" => 30,
        "quarante" => 40,
        "cinquante" => 50,
        "soixante" => 60,
        "septante" => 70,
        "huitante" | "octante" => 80,
        "nonante" => 90,
        _ => return None,
    })
}

/// 1 à 99 au début de `p` : valeur et nombre d'éléments lus.
fn below_100(p: &[&str]) -> Option<(u32, usize)> {
    let at = |i: usize| p.get(i).copied().unwrap_or("");
    // De 10 à 19 : « dix-sept », « treize ».
    let ten_to_19 = |i: usize| match (at(i), unit(at(i + 1))) {
        ("dix", Some(u @ 7..=9)) => Some((10 + u, 2)),
        (w, _) => teen(w).map(|v| (v, 1)),
    };
    let (base, used) = if at(0) == "quatre" && matches!(at(1), "vingt" | "vingts") {
        (80, 2)
    } else if let Some(t) = ten(at(0)) {
        (t, 1)
    } else {
        return ten_to_19(0).or_else(|| unit(at(0)).map(|u| (u, 1)));
    };
    // « vingt et un », « soixante et onze » : « et » seulement devant un et onze.
    let and = usize::from(at(used) == "et" && matches!(at(used + 1), "un" | "une" | "onze"));
    let next = used + and;
    if matches!(base, 60 | 80)
        && let Some((v, n)) = ten_to_19(next)
    {
        return Some((base + v, next + n));
    }
    match unit(at(next)) {
        Some(u) => Some((base + u, next + 1)),
        None => Some((base, used)),
    }
}

/// 1 à 999, ou 1 100 à 1 999 (« dix-neuf cent quarante »).
fn below_1000(p: &[&str]) -> Option<(u32, usize)> {
    let is_cent = |i: usize| matches!(p.get(i), Some(&"cent" | &"cents"));
    let (hundreds, used) = if is_cent(0) {
        (1, 1)
    } else {
        match below_100(p)? {
            (v @ (2..=9 | 11..=19), n) if is_cent(n) => (v, n + 1),
            small => return Some(small),
        }
    };
    let (rest, n) = below_100(&p[used..]).unwrap_or((0, 0));
    Some((hundreds * 100 + rest, used + n))
}

fn number(p: &[&str]) -> Option<(u32, usize)> {
    let is_mille = |i: usize| p.get(i) == Some(&"mille");
    let (thousands, used) = if is_mille(0) {
        (1, 1)
    } else {
        match below_1000(p)? {
            (v, n) if is_mille(n) => (v, n + 1),
            small => return Some(small),
        }
    };
    let (rest, n) = below_1000(&p[used..]).filter(|(v, _)| *v < 1000).unwrap_or((0, 0));
    Some((thousands * 1000 + rest, used + n))
}

/// Le nombre qui commence au mot `i`, s'il y en a un.
fn find(words: &[&str], i: usize) -> Option<Found> {
    // Éléments séparés aux traits d'union, avec le mot dont chacun provient.
    // Une ponctuation termine le nombre.
    let mut parts: Vec<(String, usize)> = Vec::new();
    for (j, w) in words.iter().enumerate().skip(i).take(12) {
        let (core, tail) = split_word(w);
        parts.extend(core.split('-').map(|p| (p.to_string(), j)));
        if !tail.is_empty() {
            break;
        }
    }
    let refs: Vec<&str> = parts.iter().map(|(p, _)| p.as_str()).collect();
    let (value, used, leading_zero) = if refs.first() == Some(&"zéro") {
        (unit(refs.get(1)?)?, 2, true)
    } else {
        let (v, n) = number(&refs)?;
        (v, n, false)
    };
    let end = parts[used - 1].1;
    let rest = |k: usize| refs.get(k).copied().unwrap_or("");
    // Mot entamé (« vingt-cinquième ») ou ordinal (« vingt et unième ») : pas un nombre.
    let word_cut = parts.get(used).is_some_and(|(_, j)| *j == end);
    let ordinal = rest(used).ends_with("ième") || (rest(used) == "et" && rest(used + 1).ends_with("ième"));
    (!word_cut && !ordinal).then_some(Found { value, len: end + 1 - i, leading_zero })
}

/// « 2013 », « 12 500 » : les milliers sont séparés à partir de 10 000.
fn digits(n: u32) -> String {
    if n < 10_000 { n.to_string() } else { format!("{}\u{202f}{:03}", n / 1000, n % 1000) }
}

/// Écrit en chiffres les nombres dictés de `text`.
pub fn to_digits(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let core = |i: usize| words.get(i).map(|w| split_word(w).0).unwrap_or_default();
    let tail = |i: usize| split_word(words[i]).1;
    let mut out: Vec<String> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        // Au moins quatre nombres de suite : numéro de téléphone, code…
        let mut run = Vec::new();
        let mut j = i;
        while let Some(f) = find(&words, j).filter(|f| f.value < 100) {
            j += f.len;
            run.push(f);
            if !tail(j - 1).is_empty() {
                break;
            }
        }
        if run.len() >= 4 {
            let list: Vec<String> = run
                .iter()
                .map(|f| if f.leading_zero { format!("0{}", f.value) } else { f.value.to_string() })
                .collect();
            out.push(format!("{}{}", list.join(" "), tail(j - 1)));
            i = j;
            continue;
        }
        let Some(f) = find(&words, i).filter(|f| !f.leading_zero) else {
            out.push(words[i].to_string());
            i += 1;
            continue;
        };
        let end = i + f.len;
        let closed = !tail(end - 1).is_empty();
        // « trois virgule cinq » → « 3,5 ».
        if !closed
            && core(end) == "virgule"
            && tail(end).is_empty()
            && let Some(d) = find(&words, end + 1)
        {
            let zero = if d.leading_zero { "0" } else { "" };
            i = end + 1 + d.len;
            out.push(format!("{},{zero}{}{}", digits(f.value), d.value, tail(i - 1)));
        } else {
            let after_million =
                i > 0 && matches!(core(i - 1).as_str(), "million" | "millions" | "milliard" | "milliards");
            let percent = !closed && (core(end) == "pourcent" || (core(end) == "pour" && core(end + 1) == "cent"));
            let alone = matches!(core(i).as_str(), "cent" | "mille") && f.len == 1;
            if (f.value > 16 && !alone && !after_million) || percent {
                out.push(format!("{}{}", digits(f.value), tail(end - 1)));
            } else {
                out.extend(words[i..end].iter().map(|w| w.to_string()));
            }
            i = end;
        }
        // « 30 pour cent » → « 30 % ».
        if out.last().is_some_and(|w| w.ends_with(|c: char| c.is_ascii_digit())) {
            let n = if core(i) == "pourcent" { 1 } else { 2 };
            if n == 1 || (core(i) == "pour" && core(i + 1) == "cent") {
                out.push(format!("%{}", tail(i + n - 1)));
                i += n;
            }
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::to_digits;

    #[track_caller]
    fn check(cases: &[(&str, &str)]) {
        for (spoken, written) in cases {
            assert_eq!(&to_digits(spoken).replace('\u{202f}', " "), written, "« {spoken} »");
        }
    }

    #[test]
    fn writes_large_numbers_in_digits() {
        check(&[
            ("en mille neuf cent soixante-seize, trente pour cent du site", "en 1976, 30 % du site"),
            ("la réforme de deux mille treize.", "la réforme de 2013."),
            ("le onze septembre deux mille un", "le onze septembre 2001"),
            ("en dix-neuf cent quarante", "en 1940"),
            ("quatre-vingt-dix-neuf et quatre-vingts", "99 et 80"),
            ("soixante et onze ou soixante-dix-sept", "71 ou 77"),
            ("vingt et une heures", "21 heures"),
            ("dix-huit heures trente", "18 heures 30"),
            ("deux cent mille euros", "200 000 euros"),
            ("douze mille cinq cents lignes", "12 500 lignes"),
            ("vingt millions", "20 millions"),
            ("trois virgule cinq", "3,5"),
            ("cinq pourcent", "5 %"),
            ("cent pour cent.", "100 %."),
        ]);
    }

    #[test]
    fn keeps_what_is_usually_written_in_letters() {
        for same in [
            "un ami et deux chats",
            "les trois premiers, puis seize autres",
            "mille mercis et cent fois pardon",
            "les mille et une nuits",
            "deux trois choses",
            "le vingt et unième siècle",
            "le vingt-cinquième jour",
            "le deux mille treizième",
            "trois millions cinq cent mille",
            "je cherche une personne neuve",
            "zéro défaut",
            "la version 3.5 de 2024",
            "",
        ] {
            check(&[(same, same)]);
        }
    }

    #[test]
    fn writes_phone_numbers() {
        check(&[(
            "appelle le zéro six douze trente-quatre cinquante-six soixante-dix-huit.",
            "appelle le 06 12 34 56 78.",
        )]);
    }
}
