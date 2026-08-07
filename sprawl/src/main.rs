extern crate core;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::{fs, panic};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;
use sprawl_core::{dir_walk, index, path_list, util, doc_store};
use std::fs::OpenOptions; 
use sprawl_core::doc_store::get_entry;

mod loading_screen;

const DETACHED_PROCESS: u32 = 0x00000008;
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn main() {
    panic::set_hook(Box::new(|panic_info| {
        println!("\n================ RUST PANIC DETECTED ================");
        println!("{}", panic_info);
        println!("=====================================================");
        println!("\nPress Enter to exit...");

        let mut string = String::new();
        let _ = io::stdin().read_line(&mut string);
    }));


    
    println!("Sprawl interactive console. Type `help` for commands, `exit` to quit.");


    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    if !cli_args.is_empty() {
        dispatch(&cli_args);
    }

    loop {
        print!("sprawl> ");
        io::stdout().flush().unwrap();

        let mut input = String::new();
        // read_line returns 0 on EOF (e.g. input piped in and closed) — treat that as exit.
        if io::stdin().read_line(&mut input).unwrap_or(0) == 0 {
            break;
        }

        let tokens: Vec<String> = input
            .trim()
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        if tokens.is_empty() {
            continue;
        }

        if tokens[0].eq_ignore_ascii_case("exit") || tokens[0].eq_ignore_ascii_case("quit") {
            break;
        }

        dispatch(&tokens);
    }

    println!("Goodbye.");
}


fn dispatch(tokens: &[String]) {
    // Signal the companion overlay/pipe listener to pause before we touch the index.
    if send_signal("HALT!").is_ok() {
        sleep(Duration::from_millis(700));
    }

    match tokens[0].to_ascii_lowercase().as_str() {
        "init" => {
            let Some(folder) = tokens.get(1) else {
                eprintln!("Usage: init <folder>");
                return;
            };

            let mut folder = folder.clone();
            if(!folder.ends_with("\\")) {
                folder.push_str("\\SprawlIndexes\\");
            }
            else {
                folder.push_str("SprawlIndexes\\");
            }

            fs::create_dir_all(folder.clone()).expect("Folder_Made");
            let spooder = loading_screen::SpiderSpinner::start();
            let (p, _) = make_posting(folder.as_str());
            let (doc_id, i_doc_id) = (doc_store::make_docstore(folder.clone().as_str()), doc_store::make_docstore((folder.clone() + "Inv").as_str()));
            build_index(folder.as_str(), p, &doc_id, &i_doc_id);
            spooder.stop();
        }
        "search" => {
            let Some(name) = tokens.get(1) else {
                eprintln!("Usage: search <filename>");
                return;
            };

            let last_path = match load_last_path() {
                Ok(p) => p,
                Err(_) => {
                    eprintln!("No index found. Run `init <folder>` first.");
                    return;
                }
            };



            let post_dir = last_path.clone() + "SprawlInvPostings";
            let posting = path_list::create_path_list(post_dir.as_str());
            let ids = doc_store::make_docstore((last_path.to_string() + "Inv").as_str());

            search_index(name, posting, ids);
        }
        "help" => print_usage(),
        other => {
            eprintln!("Unknown command: {other}");
            print_usage();
        }
    }

    spawn_updater();
}

fn print_usage() {
    println!("Commands:");
    println!("  init <folder>     Create/update the search index for <folder>");
    println!("  search <name>     Search the index for a file matching <name>");
    println!("  help              Show this message");
    println!("  exit | quit       Leave sprawl");
}

fn config_file() -> PathBuf {
    let mut p = std::env::current_exe().unwrap();
    p.set_file_name(".last_index_path.txt");
    p
}

fn ds_file() -> PathBuf {
    let mut p = std::env::current_exe().unwrap();
    p.set_file_name(".las_doc_id.txt");
    p
}



fn save_last_path(path: &str) {
    std::fs::write(config_file(), path).unwrap();
}

fn save_last_ds_id(id: u32) { std::fs::write(ds_file(), id.to_string()).unwrap(); }


fn load_last_path() -> io::Result<String> {
    std::fs::read_to_string(config_file())
}


pub fn send_signal(cmd: &str) -> Result<(), std::io::Error> {
    let mut pipe = OpenOptions::new()
        .write(true)
        .open(r"\\.\pipe\sprawl_control")?;

    pipe.write_all(cmd.as_bytes())?;
    Ok(())
}

fn spawn_updater() {
    sleep(Duration::from_millis(700));
    let mut updater = std::env::current_exe().unwrap();
    updater.set_file_name("sprawl-search.exe");

    if let Err(e) = Command::new(updater)
        .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn()
    {
        eprintln!("Failed to start updater: {e}");
    }

}

fn make_posting(folder: &str) -> (sled::Db, sled::Db) {
    let path = Path::new(folder);

    let dirs = dir_walk::get_folders(path.parent().unwrap());

    let postings =
        path_list::create_path_list((path.to_str().unwrap().to_string() + "SprawlPostings").as_str());
    let in_postings = path_list::create_path_list(
        (path.to_str().unwrap().to_string() + "SprawlInvPostings").as_str(),
    );

    let mut idx = HashMap::<String, u64>::new();
    let mut ridx = HashMap::<u64, String>::new();

    for dir in dirs {
        let dir_name = dir.to_str().unwrap();

        let Some(frn) = sprawl_core::win_helper::get_frn(dir_name) else {
            continue;
        };
        idx.insert(dir_name.to_string(), frn);
        ridx.insert(frn, dir_name.to_string());
    }

    for (path, id) in idx {
        postings
            .insert(path.to_string().into_bytes(), &id.to_be_bytes())
            .unwrap();
        in_postings
            .insert(&id.to_be_bytes(), path.to_string().into_bytes())
            .unwrap();
    }

    postings.flush().unwrap();
    in_postings.flush().unwrap();

    (postings, in_postings)
}


fn build_index(folder: &str, postings: sled::Db, ds: &sled::Db, ids: &sled::Db) {

    let path = Path::new(folder);
    let mut path = path.to_path_buf();
    let path_str: String = path.to_str().unwrap().to_string();
    let index_db = index::create_index(path.to_str().unwrap());

    println!("Building index for {}", path_str);

    let paths = dir_walk::files(path.parent().unwrap());

    let mut idx = HashMap::<String, Vec<u32>>::new();

    let mut i: u32 = 0;





    for file in paths {
        let file_name = file.file_name().unwrap().to_str().unwrap().to_string();
        for trigram in util::make_trigram(file_name) {
            let dir_id = path_list::get_path_inv(&postings, file.parent().unwrap().to_str().unwrap());
            let file_name = file.file_name().unwrap().to_str().unwrap().to_string();

        

            let ent = index::Entry {
                dir: dir_id,
                file_name,
            };


            idx.entry(trigram).or_default().push(i);

            let enc_entry = bincode::serde::encode_to_vec(
                &ent,
                bincode::config::standard()
            ).unwrap();

            ds.insert(enc_entry.clone(), bincode::serde::encode_to_vec(&i, bincode::config::standard()).unwrap()).unwrap();
            ids.insert(bincode::serde::encode_to_vec(&i, bincode::config::standard()).unwrap(), enc_entry).unwrap();

            


        }
        i += 1;
    }

    for (trigram, postings) in idx {
        let postings_enc = bincode::serde::encode_to_vec(
            &postings,
            bincode::config::standard()
        ).unwrap();
        index_db.insert(bincode::serde::encode_to_vec(trigram, bincode::config::standard()).unwrap(), postings_enc).unwrap();
    }

    index_db.flush().unwrap();
    ds.flush().unwrap();
    ids.flush().unwrap();

    save_last_path(path_str.as_str());
    save_last_ds_id(i);

    println!("Index built for {}", path_str);
}

fn search_index(name: &str, postings: sled::Db, ids: sled::Db) {
    let folder = match load_last_path() {
        Ok(f) => f,
        Err(_) => {
            eprintln!("No index found. Run `init <folder>` first.");
            return;
        }
    };
    let path = Path::new(&folder);
    let index_db = index::create_index(path.to_str().unwrap());

    

    println!("Searching : {}", load_last_path().unwrap());


    let trigrams = util::make_trigram(name.to_string());
    let mut res: HashSet<u32> = HashSet::new();
    for trigram in trigrams {
        let paths = index::get_files(&index_db, &trigram);

        if paths.is_empty() {
            continue;
        }

        if !res.is_empty() {
            res.retain(|x| paths.contains(x));
        } else {
            res = paths;
        }
    }


    let mut clean_vec: Vec<index::Entry> = Vec::new();

    for id in res {
        let ent: index::Entry = match get_entry(&ids, id) {
            Some(e) => e,
            None => {continue;}
        };
        if postings.get(&ent.dir.to_be_bytes()).unwrap().is_some() {
            clean_vec.push(ent);
        }
    }

    let files = clean_vec.iter().collect::<Vec<_>>();
    for (i, path) in files.iter().enumerate() {
        let file_name = &path.file_name;
        let dir_id = path.dir;

        let dir_name = path_list::get_path(&postings, dir_id);
        println!(
            "{}. {}",
            i + 1,
            (dir_name.to_str().unwrap().to_owned() + "\\" + file_name.as_str()).as_str()
        );
    }

    if files.is_empty() {
        println!("No matches found.");
        return;
    }

    println!("Select a file number to open in Explorer (or press Enter to skip):");
    let mut no = String::new();
    if io::stdin().read_line(&mut no).is_err() {
        return;
    }

    let no = no.trim();
    if no.is_empty() {
        return;
    }

    let Ok(choice) = no.parse::<usize>() else {
        eprintln!("Not a number: {no}");
        return;
    };

    let Some(file) = choice.checked_sub(1).and_then(|i| files.get(i)) else {
        eprintln!("Out of range: {choice}");
        return;
    };

    let file_name = &file.file_name;
    let dir_id = file.dir;
    let dir_name = path_list::get_path(&postings, dir_id);

    if let Err(e) = Command::new("explorer")
        .arg("/select,")
        .arg(dir_name.to_str().unwrap().to_owned() + "\\" + file_name.as_str())
        .spawn()
    {
        eprintln!("Failed to open explorer: {e}");
    }
}