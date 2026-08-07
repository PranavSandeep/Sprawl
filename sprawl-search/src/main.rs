mod update_helper;

use std::io::Write;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration};
use windows::Win32::System::Ioctl::*;
use std::process::*;
use std::sync::atomic::{AtomicI64, Ordering};
use sprawl_core::{doc_store, win_helper};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
use sprawl_core::index::{create_index};
use sprawl_core::path_list::create_path_list;
use sprawl_core::util::{pause_file};
use sprawl_core::win_helper::{get_filename, get_frn_from_record, get_parent_frn_from_record, get_volume, query_journal};
use crate::update_helper::{handle_dir_rename, handle_file_cd, handle_remove_from_dir, handle_rename_and_move, index_new_subtree, start_pipe_listener};
use std::panic;

//Sprawl indexer. This runs in the background adjacent to the main application searching for update and changes in the files


static LAST_SAFE_USN: AtomicI64 = AtomicI64::new(0);
fn main() {

    panic::set_hook(Box::new(|panic_info| {
        let usn = LAST_SAFE_USN.load(Ordering::SeqCst);
        eprintln!("\n================ SPRAWL INDEXER PANIC ================");
        eprintln!("{}", panic_info);
        eprintln!("Saving USN ({}) to skip the record that caused this...", usn);
        eprintln!("=======================================================");

        win_helper::save_usn(usn);
        std::process::exit(1);
    }));

    println!("Live indexer starting at: {}!", std::env::current_dir().unwrap().to_str().unwrap());

    let inv_postings = create_path_list(&*(load_last_path() + "SprawlInvPostings"));
    let postings = create_path_list(&*(load_last_path() + r"SprawlPostings"));
    let db = create_index(&*(load_last_path()));
    let (doc_id, i_doc_id) = (doc_store::make_docstore(&*load_last_path().as_str()), doc_store::make_docstore(&(load_last_path().to_string() + "Inv").as_str()));


    // for res in doc_id.iter() {
    //
    //     let (key,value) = res.unwrap();
    //
    //     let (key, _): (Entry, _) = bincode::serde::decode_from_slice(&key, bincode::config::standard()).unwrap();
    //     let (val, _) : (u32, _) = bincode::serde::decode_from_slice(&value, bincode::config::standard()).unwrap();
    //
    //     println!("{:?} to {}", key, val);
    // }



    let handle = match get_volume(r"\\.\C:") {
        Ok(handle) => handle,
        Err(e) => { println!("{:?}", e);sleep(Duration::from_secs(5)); return; }
    };
    //Wait for pipe
    start_pipe_listener(); //Getting piped mmfg~

    loop {

        let (res, _) = pause_file();
        if res {
            println!("Pausing file");
            std::process::exit(0);
        }


        let data: USN_JOURNAL_DATA_V2 = win_helper::query_usn(handle);

        let target_usn = data.NextUsn;



        let mut start_usn = win_helper::read_usn();



        LAST_SAFE_USN.store(data.NextUsn, Ordering::SeqCst);



        while start_usn < target_usn {
            let usn_params = query_journal(data, start_usn);

            let (buffer, bytes_retured) = win_helper::get_usn_record(handle, &usn_params).unwrap();

            if bytes_retured <= 8 { break; }

            let next_start_usn = i64::from_le_bytes(buffer[0..8].try_into().unwrap());
            let mut offset = std::mem::size_of::<i64>();

            while offset < bytes_retured as usize {
                let record =
                    unsafe { &*(buffer.as_ptr().add(offset) as *const USN_RECORD_V3) };
                if record.RecordLength == 0 { break; }



                let mut advance = record.RecordLength as usize;

                let parent_frn_slice: [u8; 16] = record.ParentFileReferenceNumber.Identifier.try_into().unwrap();
                let pfrn128: u128 = u128::from_le_bytes(parent_frn_slice);

                let parent_frn: u64 = pfrn128 as u64;

                let parent_path = match inv_postings.get(parent_frn.to_be_bytes()).unwrap()
                {
                    Some(p) => String::from_utf8(p.to_vec()).unwrap(),
                    None => "Path not found".to_string(),
                };

                if is_under_sprawl_indexes(&parent_path) {
                    offset += advance;
                    continue;
                }


                let reason = decode_reason(record.Reason);


                //Rename alone needs to be out since it doesn't work with postings
                if (reason.contains(&"RENAME_OLD_NAME")) {
                    let name_offset = offset + record.RecordLength as usize;

                    let name_record = unsafe { &*(buffer.as_ptr().add(name_offset) as *const USN_RECORD_V3) };

                    // Record is corrupted, continue.
                    if(name_record.RecordLength < size_of::<USN_RECORD_V3>() as u32) {
                        offset += advance;
                        continue;
                    }

                    let old_name = get_filename(record);

                    let new_name = get_filename(name_record);


                    let old_parent_frn = get_parent_frn_from_record(record);
                    let new_parent_frn = get_parent_frn_from_record(name_record);

                    let is_dir = record.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0;

                    let old_parent_known = inv_postings.get(old_parent_frn.to_be_bytes()).unwrap().is_some();
                    let new_parent_known = inv_postings.get(new_parent_frn.to_be_bytes()).unwrap().is_some();

                    match (old_parent_known, new_parent_known, is_dir) {
                        (true, true, true) => {
                            let frn = get_frn_from_record(record);
                            handle_dir_rename(&postings, &inv_postings, frn, old_parent_frn, new_parent_frn, &old_name, &new_name);
                        }

                        (true, true, false) => {
                            handle_rename_and_move(&db, &old_name, &new_name, old_parent_frn, new_parent_frn, &(doc_id), &(i_doc_id));
                        }
                        (false, true, true) => {
                            let new_parent_path = String::from_utf8(inv_postings.get(new_parent_frn.to_be_bytes()).unwrap().unwrap().to_vec()).unwrap();
                            let new_full_path = format!("{}\\{}", new_parent_path, new_name);
                            index_new_subtree(&db, &postings, &inv_postings, &new_full_path, &doc_id, &i_doc_id, load_last_did());
                        }

                        (false, true, false) => {
                            let did = load_last_did();
                            handle_file_cd(&db, &new_name, new_parent_frn, false, &i_doc_id, &doc_id, did);
                        }

                        (true, false, true) => {
                            handle_remove_from_dir(&postings, &inv_postings, old_parent_frn, &get_filename(record));
                        }

                        (true, false, false) => {
                            handle_file_cd(&db, &old_name, old_parent_frn, true, &i_doc_id, &doc_id, load_last_did());
                        }

                        (false, false, _) => {}
                    }
                    advance = record.RecordLength as usize + name_record.RecordLength as usize;
                }

                if (parent_path != "Path not found") {
                    let reason = decode_reason(record.Reason);

                    if (reason.contains(&"FILE_CREATE")) {
                        if ((record.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) != 0) {
                            let frn = get_frn_from_record(&record);
                            let parent_frn = get_parent_frn_from_record(&record);
                            let directory_name = get_filename(record);

                            let final_path = String::from_utf8(inv_postings.get(parent_frn.to_be_bytes()).unwrap().unwrap().to_vec()).unwrap() + "\\" + &directory_name;

                            inv_postings.insert(frn.to_be_bytes(), final_path.as_bytes().to_vec());
                            postings.insert(final_path.as_bytes().to_vec(), frn.to_be_bytes().to_vec());
                        } else {
                            handle_file_cd(&db, get_filename(record).as_str(), parent_frn as u64, false, &i_doc_id, &doc_id , load_last_did());
                        }
                    }


                    if (reason.contains(&"FILE_DELETE")) {
                        if (record.FileAttributes & FILE_ATTRIBUTE_DIRECTORY.0) != 0 {
                            handle_remove_from_dir(&postings, &inv_postings, parent_frn, &get_filename(record));
                        } else {
                            handle_file_cd(&db, get_filename(record).as_str(), parent_frn, true, &i_doc_id, &doc_id, load_last_did());
                        }
                    }

                }

                offset += advance;

            }

            start_usn = next_start_usn;

        }

        win_helper::save_usn(data.NextUsn);

    }

}



fn is_under_sprawl_indexes(path: &str) -> bool {
    path.split('\\').any(|component| component.eq_ignore_ascii_case("SprawlIndexes"))
}

pub fn config_file() -> PathBuf {
    let mut p = std::env::current_exe().unwrap();
    p.set_file_name(".last_index_path.txt");
    p
}


pub fn load_last_path() -> String {
    std::fs::read_to_string(config_file())
        .expect("No index found. Run `--init <folder>` first.")

}

pub fn ds_file() -> PathBuf {
    let mut p = std::env::current_exe().unwrap();
    p.set_file_name(".las_doc_id.txt");
    p
}

pub fn load_last_did() -> u32 {

    let id = std::fs::read_to_string(ds_file()).unwrap();
    id.parse::<u32>().unwrap()
}

pub fn save_did(id: u32) {
    std::fs::write(ds_file(), id.to_string()).unwrap();
}



pub fn decode_reason(reason: u32) -> Vec<&'static str> {
    let mut reasons = Vec::new();

    if reason & USN_REASON_DATA_OVERWRITE != 0 {
        reasons.push("DATA_OVERWRITE");
    }
    if reason & USN_REASON_DATA_EXTEND != 0 {
        reasons.push("DATA_EXTEND");
    }
    if reason & USN_REASON_DATA_TRUNCATION != 0 {
        reasons.push("DATA_TRUNCATION");
    }
    if reason & USN_REASON_NAMED_DATA_OVERWRITE != 0 {
        reasons.push("NAMED_DATA_OVERWRITE");
    }
    if reason & USN_REASON_NAMED_DATA_EXTEND != 0 {
        reasons.push("NAMED_DATA_EXTEND");
    }
    if reason & USN_REASON_NAMED_DATA_TRUNCATION != 0 {
        reasons.push("NAMED_DATA_TRUNCATION");
    }
    if reason & USN_REASON_FILE_CREATE != 0 {
        reasons.push("FILE_CREATE");
    }
    if reason & USN_REASON_FILE_DELETE != 0 {
        reasons.push("FILE_DELETE");
    }
    if reason & USN_REASON_RENAME_OLD_NAME != 0 {
        reasons.push("RENAME_OLD_NAME");
    }
    if reason & USN_REASON_RENAME_NEW_NAME != 0 {
        reasons.push("RENAME_NEW_NAME");
    }
    if reason & USN_REASON_BASIC_INFO_CHANGE != 0 {
        reasons.push("BASIC_INFO_CHANGE");
    }
    if reason & USN_REASON_HARD_LINK_CHANGE != 0 {
        reasons.push("HARD_LINK_CHANGE");
    }
    if reason & USN_REASON_COMPRESSION_CHANGE != 0 {
        reasons.push("COMPRESSION_CHANGE");
    }
    if reason & USN_REASON_ENCRYPTION_CHANGE != 0 {
        reasons.push("ENCRYPTION_CHANGE");
    }
    if reason & USN_REASON_OBJECT_ID_CHANGE != 0 {
        reasons.push("OBJECT_ID_CHANGE");
    }
    if reason & USN_REASON_REPARSE_POINT_CHANGE != 0 {
        reasons.push("REPARSE_POINT_CHANGE");
    }
    if reason & USN_REASON_SECURITY_CHANGE != 0 {
        reasons.push("SECURITY_CHANGE");
    }
    if reason & USN_REASON_INDEXABLE_CHANGE != 0 {
        reasons.push("INDEXABLE_CHANGE");
    }
    if reason & USN_REASON_INTEGRITY_CHANGE != 0 {
        reasons.push("INTEGRITY_CHANGE");
    }
    if reason & USN_REASON_STREAM_CHANGE != 0 {
        reasons.push("STREAM_CHANGE");
    }
    if reason & USN_REASON_CLOSE != 0 {
        reasons.push("CLOSE");
    }

    reasons
}

