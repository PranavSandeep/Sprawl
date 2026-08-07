use sprawl_core::*;
use std::collections::{HashMap, HashSet};
use std::fmt::format;
use sprawl_core::index::Entry;
use sprawl_core::win_helper::get_frn;
use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::FromRawHandle;
use std::panic::Location;
use std::process::id;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
use windows_sys::Win32::System::Pipes::*;

//Get the pipe from the main app
pub fn start_pipe_listener() {

    std::thread::spawn(|| {
        let pipe_name : Vec<u16> = OsStr::new(r"\\.\pipe\sprawl_control")
            .encode_wide()
            .chain(Some(0))
            .collect();

        loop {
            unsafe {
                let handle = windows_sys::Win32::System::Pipes::CreateNamedPipeW(
                    pipe_name.as_ptr(),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                    1,
                    1024,
                    1024,
                    0,
                    std::ptr::null(),
                );

                if handle == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
                    break;
                }

                let connected = windows_sys::Win32::System::Pipes::ConnectNamedPipe(
                    handle,
                    std::ptr::null_mut(),
                );

                let error = windows_sys::Win32::Foundation::GetLastError();
                if connected != 0 || error == windows_sys::Win32::Foundation::ERROR_PIPE_CONNECTED {
                    let mut pipe_file = File::from_raw_handle(handle as _);
                    let mut buffer = String::new();

                    if pipe_file.read_to_string(&mut buffer).is_ok() {
                        let cmd = buffer.trim();
                        if cmd == "EXIT" || cmd == "HALT!" || cmd == "PAUSE" {
                            println!("[sprawl-search] Shutdown signal received. Exiting process...");

                            // Disconnect pipe cleanly before exit
                            windows_sys::Win32::System::Pipes::DisconnectNamedPipe(handle);
                            windows_sys::Win32::Foundation::CloseHandle(handle);

                            // Exit process immediately to unlock Sled databases
                            std::process::exit(0);
                        }
                    }
                }

            }
        }
    });
}

pub fn check_valid_directory(path: &str, index: &str) -> bool
{
    path.starts_with(index)
}
pub fn handle_file_cd(index: &sled::Db, file_name: &str, parent_frn: u64, delete: bool, ids: &sled::Db, ds: &sled::Db, latest_no: u32) {

    let entry = Entry {
        file_name: file_name.to_string(),
        dir : parent_frn

    };

    let ent_enc = bincode::serde::encode_to_vec(&entry, bincode::config::standard()).unwrap();


    let mut del_id = 0;
    let mut i = latest_no + 1;
    let mut did_enc = bincode::encode_to_vec(i + 1, bincode::config::standard()).unwrap();
    while(ids.contains_key(&did_enc).unwrap()) {

        i+=1;
        did_enc = bincode::serde::encode_to_vec(i, bincode::config::standard()).unwrap();

    }
    if(!delete)
    {

        //Perform check to see if entry already exists in ds(Lazy method to get rid of duplicate)

        match ds.get(&ent_enc).unwrap() {
            Some(k) => {
                match ds.remove(&ent_enc) {
                    Ok(Some(V)) => {},
                    Ok(None) => {println!("DS Value not found")},
                    Err(e) => {println!("DS Value not found: {}", e)},
                }
                match ids.remove(&k) {
                    Ok(Some(V)) => {},
                    Ok(None) => {println!("IDS Value not found")},
                    Err(e) => {println!("IDS Value not found: {}", e)},
                }
            }

            None => {}
        }

        ds.insert(bincode::serde::encode_to_vec(&entry, bincode::config::standard()).unwrap(), did_enc.clone());
        ids.insert(&did_enc, bincode::serde::encode_to_vec(&entry, bincode::config::standard()).unwrap());
    }

    else {

        del_id = match doc_store::get_inv_entry(&ds, entry.clone()) {
            Some(doc_id) => doc_id,
            None => {
                {println!("Not getting entry"); return};
            }
        };
        
        let did = ds.get(ent_enc.clone()).unwrap().unwrap();
        let (did, _) : (u32, _) = bincode::serde::decode_from_slice(&did, bincode::config::standard()).unwrap();



        match ds.remove(ent_enc.clone()) {
            Ok(_) => {}
            Err(_) => println!("Unable to remove!"),
        }

        println!("Removing {} from ids", del_id);


        match ids.remove(
            bincode::serde::encode_to_vec(&del_id, bincode::config::standard()).unwrap()
        ) {
            Ok(_) => {}
            Err(_) => println!("Unable to remove!"),
        }


    }


    for trigram in sprawl_core::util::make_trigram(file_name.to_string()) {


        let mut id = sprawl_core::index::get_files(index, trigram.as_str());





        if(!delete) {
            id.insert(i);
        }
        else {
            id.remove(&del_id);
        }


        index.insert(bincode::serde::encode_to_vec(trigram, bincode::config::standard()).unwrap(), bincode::serde::encode_to_vec(&id, bincode::config::standard()).unwrap()).expect("Errror adding to index at update_handler handle_file_cd");


    }



    ds.flush().unwrap();
    ids.flush().unwrap();
    index.flush().unwrap();


}



pub fn handle_remove_from_dir(
    postings: &sled::Db,
    inv_postings: &sled::Db,
    old_parent_frn: u64,
    name: &str,
) {
    let parent_path = match inv_postings.get(old_parent_frn.to_be_bytes()).unwrap() {
        Some(p) => String::from_utf8(p.to_vec()).unwrap(),
        None => return,
    };

    let full_path = format!("{}\\{}", parent_path, name);

    let mut to_remove: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for item in postings.scan_prefix(full_path.as_bytes()) {
        let (key, item) = item.unwrap();
        if key.len() == full_path.len() || key.get(full_path.len()) == Some(&b'\\') {
            to_remove.push((key.to_vec(), item.to_vec()));
        }
    }

    for (path_key, frn_bytes) in to_remove {
        postings.remove(&path_key).unwrap();
        inv_postings.remove(&frn_bytes).unwrap();
    }

    postings.flush().unwrap();
    inv_postings.flush().unwrap();
}



pub fn handle_rename_and_move(index: &sled::Db, old_name: &str, new_name: &str, parent_frn: u64, new_parent: u64, ds: &sled::Db, ids: &sled::Db) {

    let old_entry = Entry {
        file_name : old_name.to_string(),
        dir : parent_frn
    };

    let new_entry = Entry {
        file_name: new_name.to_string(),
        dir : new_parent
    };



    let doc_id =  match doc_store::get_inv_entry(&ds, old_entry.clone()) {
        Some(doc_id) => doc_id,
        None => {return;}
    };

    let id_enc = bincode::serde::encode_to_vec(&doc_id, bincode::config::standard()).unwrap();

    ids.insert(&id_enc, bincode::serde::encode_to_vec(new_entry.clone(), bincode::config::standard()).unwrap()).unwrap();
    ds.insert(bincode::serde::encode_to_vec(new_entry.clone(), bincode::config::standard()).unwrap(), id_enc).unwrap();

    ds.remove(bincode::serde::encode_to_vec(&old_entry, bincode::config::standard()).unwrap()).unwrap();

    ds.flush().unwrap();
    ids.flush().unwrap();

    //File moved. No need to rename
    if old_name == new_name {
        return;
    }

    
    for trigram in sprawl_core::util::make_trigram(old_name.to_string()) {
        let mut ids_set = sprawl_core::index::get_files(index, trigram.as_str());
        ids_set.remove(&doc_id);
        index.insert(
            bincode::serde::encode_to_vec(&trigram, bincode::config::standard()).unwrap(),
            bincode::serde::encode_to_vec(&ids_set, bincode::config::standard()).unwrap(),
        ).unwrap();
    }

    for trigram in sprawl_core::util::make_trigram(new_name.to_string()) {
        let mut ids_set = sprawl_core::index::get_files(index, trigram.as_str());
        ids_set.insert(doc_id);
        index.insert(
            bincode::serde::encode_to_vec(&trigram, bincode::config::standard()).unwrap(),
            bincode::serde::encode_to_vec(&ids_set, bincode::config::standard()).unwrap(),
        ).unwrap();
    }

    index.flush().unwrap();

}

pub fn index_new_subtree(db: &sled::Db, postings: &sled::Db, inv_postings: &sled::Db, root_path: &str, ds: &sled::Db, ids: &sled::Db, latest_no: u32)  {

    let root = std::path::Path::new(root_path);

    for dir in dir_walk::get_folders(root) {
        let Some(frn) = get_frn(dir.to_str().unwrap()) else {
            continue;
        };
        postings.insert(dir.to_str().unwrap(), &frn.to_be_bytes());
        inv_postings.insert(&frn.to_be_bytes(), dir.to_str().unwrap());


    }

    let Some(root_frn)  = sprawl_core::win_helper::get_frn(root_path) else {
        return;
    };
    postings.insert(root_path, &root_frn.to_be_bytes());
    inv_postings.insert(&root_frn.to_be_bytes(), root_path);

    for file in dir_walk::get_folders(root) {

        let file_name = file.file_name().unwrap().to_str().unwrap().to_string();
        let Some(parent_frn) = get_frn(file.parent().unwrap().to_str().unwrap()) else {
            continue;
        };
        handle_file_cd(db, &file_name, parent_frn, false, ds, ids, latest_no);
    }

    postings.flush().unwrap();
    inv_postings.flush().unwrap();


}

pub fn handle_dir_rename(
    postings: &sled::Db,
    inv_postings: &sled::Db,
    frn: u64,
    old_parent_frn: u64,
    new_parent_frn: u64,
    old_name: &str,
    new_name: &str,
) {
    let old_parent_path = match inv_postings.get(old_parent_frn.to_be_bytes()).unwrap() {
        Some(p) => String::from_utf8(p.to_vec()).unwrap(),
        None => return, // can't resolve parent, skip rather than corrupt the index
    };
    let new_parent_path = match inv_postings.get(new_parent_frn.to_be_bytes()).unwrap() {
        Some(p) => String::from_utf8(p.to_vec()).unwrap(),
        None => return,
    };

    let old_full_path = format!("{}\\{}", old_parent_path, old_name);
    let new_full_path = format!("{}\\{}", new_parent_path, new_name);

    // Find the renamed dir itself plus everything nested under it
    let mut to_update: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for item in postings.scan_prefix(old_full_path.as_bytes()) {
        let (key, value) = item.unwrap();
        // guard against false prefix hits, e.g. "C:\Foo" matching "C:\FooBar"
        if key.len() == old_full_path.len() || key.get(old_full_path.len()) == Some(&b'\\') {
            to_update.push((key.to_vec(), value.to_vec()));
        }
    }

    for (old_key, frn_bytes) in to_update {
        let old_path = String::from_utf8(old_key.clone()).unwrap();
        let suffix = &old_path[old_full_path.len()..]; // "" for the dir itself, "\sub\file" for children
        let new_path = format!("{}{}", new_full_path, suffix);

        postings.remove(&old_key).unwrap();
        postings.insert(new_path.as_bytes().to_vec(), frn_bytes.clone()).unwrap();
        inv_postings.insert(frn_bytes, new_path.as_bytes().to_vec()).unwrap();
    }

    postings.flush().unwrap();
    inv_postings.flush().unwrap();
}






