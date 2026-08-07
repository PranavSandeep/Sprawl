use std::path::{ PathBuf};


pub fn create_path_list(path: &str) -> sled::Db {

    let db = sled::open(path.to_string() + "file_id").unwrap();
    
    println!("Created file ids");
    
    db
}


pub fn get_path(db: &sled::Db, no: u64) -> PathBuf {

    let bytes = db.get(no.to_be_bytes()).unwrap().expect("File not found... Wat?");

    PathBuf::from(String::from_utf8(bytes.to_vec()).unwrap())


}

pub fn get_path_inv(db: &sled::Db, path: &str) -> u64 {
    

    let bytes = db.get(path).unwrap().expect("File not found... Wat?");

    let arr = bytes.as_ref().try_into().unwrap();
    u64::from_be_bytes(arr)



}