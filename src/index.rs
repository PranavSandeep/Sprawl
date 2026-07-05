use sled;
use std::collections::HashSet;
use std::hash::Hash;
use std::path::PathBuf;

pub fn create_index(path: &str) -> sled::Db {
    let db = sled::open(path.to_string() + "index").unwrap();

    println!("Index created");

    db

}

pub fn enter_record(index: &sled::Db, key: &str, value: &str) ->  Result<(), Box<dyn std::error::Error>> {


    let mut files: HashSet<String> = if let Some(bytes) = index.get(key)? {
        serde_json::from_slice(&bytes)?
    }
    else {
        HashSet::new()
    };


    files.insert(value.to_string());
    index.insert(key.to_string(), serde_json::to_vec(&files)?)?;

    Ok(())

}

pub fn get_files(index: &sled::Db, key: &str) -> HashSet<PathBuf> {

    let mut files:HashSet<PathBuf> = if let Some(bytes) = index.get(key).unwrap() {
        serde_json::from_slice(&bytes).unwrap()
    } else {
        HashSet::new()
    };

    files
}