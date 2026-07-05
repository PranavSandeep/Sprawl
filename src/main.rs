use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

mod util;
mod dir_walk;
mod index;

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
            build_index(folder);
        }
        "--search" => {
            let name = match args.get(2) {
                Some(n) => n,
                None => {
                    eprintln!("Usage: --search <name>");
                    return;
                }
            };
            search_index(name);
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

fn build_index(folder: &str) {
    let path = Path::new(folder);
    let index_db = index::create_index(path.to_str().unwrap());

    let paths = dir_walk::files(path);

    let mut idx = HashMap::<String, HashSet<PathBuf>>::new();

    let mut i = 1;

    for file in paths {
        for trigram in util::make_trigram(file.to_str().unwrap().to_string()) {
            idx.entry(trigram)
                .or_default()
                .insert(file.clone());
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

fn search_index(name: &str) {
    let folder = load_last_path();
    let path = Path::new(&folder);
    let index_db = index::create_index(path.to_str().unwrap());

    let trigrams = util::make_trigram(name.to_string());
    let mut res: HashSet<PathBuf> = HashSet::new();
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
        println!("{}. {}", i + 1, path.display());
    }

    if files.is_empty() {
        println!("No matches found.");
        return;
    }

    println!("Select a file number to open in Explorer:");
    let mut no = String::new();
    std::io::stdin().read_line(&mut no).unwrap();

    let file = files[no.trim().parse::<usize>().unwrap() - 1];

    Command::new("explorer")
        .arg("/select,")
        .arg(file)
        .spawn().unwrap();
}