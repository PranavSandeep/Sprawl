use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

mod util;
mod dir_walk;
mod index;
mod path_list;

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        print_usage();
        return;
    }

    match args[1].as_str() {
        "--init" => {
            let folder = match args.get(2) {
                Some(f) => f,
                None => {
                    eprintln!("Usage: --init <folder>");
                    return;
                }
            };
            let (p, i) = make_posting(folder);
            build_index(folder, p, i);
        }
        "--search" => {
            let name = match args.get(2) {
                Some(n) => n,
                None => {
                    eprintln!("Usage: --search <name>");
                    return;
                }
            };

            let post_dir= load_last_path() + "SprawlInvPostings";

            let posting = path_list::create_path_list(post_dir.as_str());


            search_index(name, posting);
        }
        _ => print_usage(),
    }


}

fn print_usage() {
    println!("Usage:");
    println!("  --init <folder>     Create/update the search index for <folder>");
    println!("  --search <name>     Search the index for a file matching <name>");
}

fn config_file() -> PathBuf {
    let mut p = std::env::current_exe().unwrap();
    p.set_file_name(".last_index_path.txt");
    p
}

fn save_last_path(path: &str) {
    std::fs::write(config_file(), path).unwrap();
}

fn load_last_path() -> String {
    std::fs::read_to_string(config_file())
        .expect("No index found. Run `--init <folder>` first.")
}


fn make_posting(folder: &str) -> (sled::Db, sled::Db) {

    let path = Path::new(folder);

    let dirs = dir_walk::get_folders(path);

    let postings = path_list::create_path_list((path.to_str().unwrap().to_string() + "SprawlPostings").as_str());
    let in_postings = path_list::create_path_list((path.to_str().unwrap().to_string() + "SprawlInvPostings").as_str());

    let mut idx = HashMap::<String, u32>::new();
    let mut ridx = HashMap::<u32, String>::new();

    let mut i: u32 = 1;
    for dir in dirs {
        let dir_name = dir.to_str().unwrap();

        idx.insert(dir_name.to_string(), i);
        ridx.insert(i, dir_name.to_string());

        i+=1;
    }


    for (path, id) in idx {
        postings.insert(path.to_string().into_bytes(), &id.to_be_bytes()).unwrap();
        in_postings.insert(&id.to_be_bytes(), path.to_string().into_bytes()).unwrap();

    }


    postings.flush().unwrap();
    in_postings.flush().unwrap();

    (postings, in_postings)


}
fn build_index(folder: &str, postings: sled::Db, in_postings: sled::Db) {
    let path = Path::new(folder);
    let index_db = index::create_index(path.to_str().unwrap());


    let paths = dir_walk::files(path);

    let mut idx = HashMap::<String, Vec<index::Entry>>::new();


    let mut i = 1;

    for file in paths {
        let file_name = file.file_name().unwrap().to_str().unwrap().to_string();
        for trigram in util::make_trigram(file_name.to_string()) {


            let dir_id = path_list::get_path_inv(&postings, file.parent().unwrap().to_str().unwrap());
            let file_name = file.file_name().unwrap().to_str().unwrap().to_string();

            let ent = index::Entry{dir: dir_id, file_name };
            idx.entry(trigram)
                .or_default()
                .push(ent);
        }




        print!("Done file: {}\r", i);
        i += 1;
    }

    for (trigram, postings) in idx {
        index_db.insert(trigram, serde_json::to_vec(&postings).unwrap()).unwrap();
    }

    index_db.flush().unwrap();

    save_last_path(folder);

    println!("\nIndex built for {}", folder);
}

fn search_index(name: &str, postings: sled::Db) {
    let folder = load_last_path();
    let path = Path::new(&folder);
    let index_db = index::create_index(path.to_str().unwrap());

    let trigrams = util::make_trigram(name.to_string());
    let mut res: HashSet<index::Entry> = HashSet::new();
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



    let mut i = 1;
    let files = res.iter().collect::<Vec<_>>();
    for (i, path) in files.iter().enumerate() {
        let file_name = &path.file_name;
        let dir_id = path.dir;

        let dir_name = path_list::get_path(&postings, dir_id);
        println!("{}. {}", i + 1, (dir_name.to_str().unwrap().to_owned() + "\\" + file_name.as_str()).as_str());
    }

    if files.is_empty() {
        println!("No matches found.");
        return;
    }

    println!("Select a file number to open in Explorer:");
    let mut no = String::new();
    std::io::stdin().read_line(&mut no).unwrap();

    let file = files[no.trim().parse::<usize>().unwrap() - 1];
    let file_name = &file.file_name;
    let dir_id = file.dir;

    let dir_name = path_list::get_path(&postings, dir_id);


    Command::new("explorer")
        .arg("/select,")
        .arg(dir_name.to_str().unwrap().to_owned() + "\\" + file_name.as_str())
        .spawn().unwrap();
}