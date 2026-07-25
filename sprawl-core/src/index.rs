use sled;
use std::collections::HashSet;
use std::hash::Hash;
use serde::{Deserialize, Serialize};

#[derive(Clone, Hash, Eq, PartialEq, Serialize, Deserialize, Debug)]
pub struct Entry {
    pub dir: u64,
    pub file_name: String,
}
pub fn create_index(path: &str) -> sled::Db {
    let db = sled::open(path.to_string() + "index").unwrap();

    println!("Index created");

    db

}
pub fn get_files(index: &sled::Db, key: &str) -> HashSet<Entry> {

    let files:HashSet<Entry>= if let Some(bytes) = index.get(key).unwrap() {
        serde_json::from_slice(&bytes).unwrap()
    } else {
        HashSet::<Entry>::new()
    };

    files
}

