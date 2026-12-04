use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = changeover::run(&args);
    print!("{}", outcome.out);
    eprint!("{}", outcome.err);
    let _ = std::io::stdout().flush();
    std::process::exit(outcome.code);
}
