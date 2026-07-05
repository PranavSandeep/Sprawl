
pub fn make_trigram(name: String) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();

    chars
        .windows(3)
        .map(|w| w.iter().collect::<String>())
        .collect::<Vec<String>>()
}

