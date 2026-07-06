use sled::Db;
use std::path::{ PathBuf};


pub fn create_path_list(path: &str) -> sled::Db {

    let db = sled::open(path.to_string() + "file_id").unwrap();
    
    println!("Created file ids");
    
    db
}
pub fn add_path(db: &sled::Db, path: &str, no: u32) -> sled::Result<()> {

    db.insert(path.as_bytes(), no.to_string().into_bytes())?;

    Ok(())
}

pub fn add_path_inv(db: &sled::Db,  no: u32, path: &str) -> sled::Result<()> {

    db.insert(no.to_be_bytes(), path.to_string().into_bytes())?;

    Ok(())
}



pub fn get_path(db: &sled::Db, no: u32) -> PathBuf {

    let bytes = db.get(no.to_be_bytes()).unwrap().expect("File not found... Wat?"); 

    PathBuf::from(String::from_utf8(bytes.to_vec()).unwrap())


}

pub fn get_path_inv(db: &sled::Db, path: &str) -> u32 {

    let bytes = db.get(path).unwrap().expect("File not found... Wat?");

    let arr = bytes.as_ref().try_into().unwrap();
    u32::from_be_bytes(arr)



}