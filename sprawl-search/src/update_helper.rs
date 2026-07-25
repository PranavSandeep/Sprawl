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
    pub fn handle_file_cd(index: &sled::Db, file_name: &str, parent_frn: u64, delete: bool) {


        for trigram in sprawl_core::util::make_trigram(file_name.to_string()) {

            let mut idx: HashSet<Entry> = sprawl_core::index::get_files(index, trigram.as_str());
            let entry = Entry {
                file_name: file_name.to_string(),
                dir : parent_frn

            };

            if(!delete) {
                idx.insert(entry);
            }
            else {
                idx.remove(&entry);
            }


            index.insert(trigram, serde_json::to_vec(&idx).unwrap());


        }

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


    pub fn handle_rename_and_move(index: &sled::Db, old_name: &str, new_name: &str, parent_frn: u64, new_parent: u64) {


        let old_entry = Entry {
            file_name : old_name.to_string(),
            dir : parent_frn
        };

        let new_entry = Entry {
            file_name: new_name.to_string(),
            dir : new_parent
        };
        //File has been moved, retarget parent
        if(new_name == old_name) {

            for trigram in sprawl_core::util::make_trigram(new_name.to_string()) {
                let mut idx: HashSet<Entry> = sprawl_core::index::get_files(index, trigram.as_str());

                idx.remove(&old_entry);
                idx.insert(new_entry.clone());



                index.insert(trigram, serde_json::to_vec(&idx).unwrap());
            }

            index.flush().unwrap();
            return;

        }



        for trigram in sprawl_core::util::make_trigram(old_name.to_string()) {

            let mut idx: HashSet<Entry> = sprawl_core::index::get_files(index, trigram.as_str());
            idx.remove(&old_entry);

            index.insert(&trigram, serde_json::to_vec(&idx).unwrap());

        }

        for trigram in sprawl_core::util::make_trigram(new_name.to_string()) {
            let mut idx: HashSet<Entry> = sprawl_core::index::get_files(index, trigram.as_str());
            idx.insert(new_entry.clone());

            index.insert(&trigram, serde_json::to_vec(&idx).unwrap());
        }

        index.flush().unwrap();



    }

    pub fn index_new_subtree(db: &sled::Db, postings: &sled::Db, inv_postings: &sled::Db, root_path: &str)  {

        let root = std::path::Path::new(root_path);

        for dir in dir_walk::get_folders(root) {
            let frn = win_helper::get_frn(dir.to_str().unwrap());
            postings.insert(dir.to_str().unwrap(), serde_json::to_vec(&frn).unwrap());
            inv_postings.insert(serde_json::to_vec(&frn).unwrap(), dir.to_str().unwrap());


        }

        let root_frn = win_helper::get_frn(root_path);
        postings.insert(root_path, &root_frn.to_be_bytes());
        inv_postings.insert(&root_frn.to_be_bytes(), root_path);

        for file in dir_walk::get_folders(root) {

            let file_name = file.file_name().unwrap().to_str().unwrap().to_string();
            let parent_frn = get_frn(file.parent().unwrap().to_str().unwrap());
            handle_file_cd(db, &file_name, parent_frn, false);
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






