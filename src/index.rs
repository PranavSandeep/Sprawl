use sled;
use std::collections::HashSet;
use std::hash::Hash;
use serde::{Deserialize, Serialize};

#[derive(Hash, Eq, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub dir: u32,
    pub file_name: String,
}
pub fn create_index(path: &str) -> sled::Db {
    let db = sled::open(path.to_string() + "index").unwrap();

    println!("Index created");

    db

}

pub fn enter_record(index: &sled::Db, key: &str, value: Entry) ->  Result<(), Box<dyn std::error::Error>> {


    let mut files: HashSet<Entry> = if let Some(bytes) = index.get(key)? {
        serde_json::from_slice(&bytes)?
    }
    else {
        HashSet::<Entry>::new()
    };


    files.insert(value);
    index.insert(key.to_string(), serde_json::to_vec(&files)?)?;

    Ok(())

}

pub fn get_files(index: &sled::Db, key: &str) -> HashSet<Entry> {

    let files:HashSet<Entry>= if let Some(bytes) = index.get(key).unwrap() {
        serde_json::from_slice(&bytes).unwrap()
    } else {
        HashSet::<Entry>::new()
    };

    files
}

