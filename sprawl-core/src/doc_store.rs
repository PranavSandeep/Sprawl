use std::panic::Location;
use sled;
use crate::index::Entry;

pub fn make_docstore(path: &str) -> sled::Db{

    let db = sled::open(path.to_string() + "DocIds").unwrap();

    db
}

#[track_caller]
pub fn get_entry(db: &sled::Db, id: u32) -> Option<Entry> {



    let ent = db.get(bincode::serde::encode_to_vec(&id, bincode::config::standard()).unwrap()).unwrap();


    let ent = match ent {
        Some(e) => e,
        None => {return None;}
    };

    let (entry, _) : (Entry, _)= bincode::serde::decode_from_slice(&ent, bincode::config::standard()).unwrap();
    Some(entry)
}

pub fn get_inv_entry(db: &sled::Db, ent: Entry) -> Option<u32> {
    let key  = bincode::serde::encode_to_vec(&ent, bincode::config::standard()).unwrap();

    let ent = db.get(key).unwrap()?;

    let(inv, _) = bincode::serde::decode_from_slice(&ent, bincode::config::standard()).unwrap();
    
    Some(inv)
}


