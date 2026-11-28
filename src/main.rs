mod blob;

use std::{env, fs, path::Path, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let Some(command) = args.next() else {
        println!("rgit: a small Git implementation for learning");
        println!("Usage: rgit hash-object <file>");
        return ExitCode::SUCCESS;
    };

    match (command.to_str(), args.next(), args.next()) {
        (Some("hash-object"), Some(path), None) => match fs::read(&path) {
            Ok(contents) => {
                println!("{}", blob::object_id(&contents));
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("rgit: {}: {error}", Path::new(&path).display());
                ExitCode::FAILURE
            }
        },
        _ => {
            eprintln!("Usage: rgit hash-object <file>");
            ExitCode::FAILURE
        }
    }
}
