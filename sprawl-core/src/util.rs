use std::fs;
use std::fs::File;
use std::io::Write;

pub fn make_trigram(name: String) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();

    chars
        .windows(3)
        .map(|w| w.iter().collect::<String>())
        .collect::<Vec<String>>()
}

pub fn write_signal(path: &str, content: &str) -> std::io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content.as_bytes())?;

    // Forces the OS to commit the write to disk immediately
    file.sync_all()?;

    Ok(())
}

pub fn pause_file() -> (bool, String) {

    match fs::read_to_string(r"sprawl-pause.txt") {
        Ok(content) => { println!("Content: {}", content);(content.trim() == "HALT!", content) },
        Err(e) => (false, e.to_string() + "\n" + std::env::current_dir().unwrap().to_str().unwrap()),
    }


}



