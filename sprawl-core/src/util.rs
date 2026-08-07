use std::fs;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use bincode::config::standard;
use std::fmt::Debug;
use serde::de::DeserializeOwned;
use sled::Db;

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

//Debug Function only not for prod use
pub fn debug_dump<K, V>(db: &Db) -> Result<(), Box<dyn std::error::Error>>
where
    K: DeserializeOwned + Debug,
    V: DeserializeOwned + Debug,
{
    for entry in db.iter() {
        let (raw_key, raw_val) = entry?;

        let (key, _) = bincode::serde::decode_from_slice::<K, _>(&raw_key, standard())?;
        let (val, _) = bincode::serde::decode_from_slice::<V, _>(&raw_val, standard())?;

        println!("{key:?} => {val:?}");
    }

    Ok(())
}




