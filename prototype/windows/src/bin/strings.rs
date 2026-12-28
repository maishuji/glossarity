//! Step 1: finds the meaning of labels in the files of Windows.

use std::path::Path;
use std::time::Instant;
use std::{fs, process};

use glossarity_core::{Application, Translator};
use prototype_windows::translations::Translations;
use prototype_windows::{flag, option, resources};

const USAGE: &str = "usage: strings FILE.mui...
       strings [--from ko-KR] [--to en-US] [--no-menus] [--files] LABEL...
       strings [--from ko-KR] [--to en-US] [--no-menus] --check LABELS.tsv";

fn main() {
    let mut arguments: Vec<String> = std::env::args().skip(1).collect();
    let from = option(&mut arguments, "--from").unwrap_or("ko-KR".to_owned());
    let to = option(&mut arguments, "--to").unwrap_or("en-US".to_owned());
    let check = option(&mut arguments, "--check");
    let menus = !flag(&mut arguments, "--no-menus");
    let files = flag(&mut arguments, "--files");
    if arguments.is_empty() && check.is_none() {
        eprintln!("{USAGE}");
        process::exit(2);
    }
    if arguments.iter().any(|argument| argument.ends_with(".mui")) {
        for file in &arguments {
            match resources::read(Path::new(file), menus) {
                Ok(texts) => println!("{} strings  {file}", texts.len()),
                Err(error) => println!("{error}  {file}"),
            }
        }
        return;
    }

    let start = Instant::now();
    let translations = Translations::load(std::slice::from_ref(&from), &to, menus);
    println!(
        "{from} to {to}: {} files, {} skipped, {} pairs, {} ms",
        translations.files(),
        translations.skipped,
        translations.pairs,
        start.elapsed().as_millis()
    );
    if files {
        for label in &arguments {
            println!("{label}");
            for (text, files) in translations.origins(label) {
                println!("    {text}  ({})", files.len());
                for file in files {
                    println!("        {file}");
                }
            }
        }
        return;
    }
    let translator = Translator::new(vec![Box::new(translations)]);
    let answers = |label: &str| -> Vec<String> {
        let found = translator.look_up(label, &Application::new(0, "explorer.exe"));
        found.into_iter().map(|answer| answer.text).collect()
    };
    for label in &arguments {
        println!("{label}  ->  {}", answers(label).join(" | "));
    }
    if let Some(path) = check {
        let lines = fs::read_to_string(&path).expect("list of labels");
        let (mut found, mut total) = (0, 0);
        // Lines are: label, tab, expected text.
        for (label, expected) in lines.lines().filter_map(|line| line.split_once('\t')) {
            let answers = answers(label);
            let expected = expected.trim();
            let good = answers.iter().any(|a| a.eq_ignore_ascii_case(expected));
            total += 1;
            found += usize::from(good);
            let mark = if good { "ok     " } else { "MISSING" };
            println!(
                "{mark}  {label}  ->  {}  (expected {expected})",
                answers.join(" | ")
            );
        }
        println!("{found} of {total}");
    }
}
