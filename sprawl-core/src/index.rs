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
pub fn get_files(index: &sled::Db, key: &str) -> HashSet<u32> {

    let (files, _) :(HashSet<u64>, usize)= if let Some(bytes) = index.get(bincode::serde::encode_to_vec(key, bincode::config::standard()).unwrap()).unwrap() {
        bincode::serde::decode_from_slice(&bytes, bincode::config::standard()).unwrap() //Error here
    } else {
        (HashSet::<u64>::new(), 0)
    };



    let files32: HashSet<u32> = files
        .iter()
        .map(|u| *u as u32)
    .collect();

    files32
}

