use x_lang::parser::{ParserOptions, parse_str};
fn main() {
    for src in [
        "print(({ a: 7 }))",
        "print(match ({ 200: 7 }) { { 200: v } => v, _ => 0 })",
    ] {
        match parse_str(src, ParserOptions::default()) {
            Ok(_) => println!("strict {src:?} => OK"),
            Err(e) => println!("strict {src:?} => ERR {}", e.message),
        }
        let opts = ParserOptions {
            recover_errors: true,
            ..ParserOptions::default()
        };
        match parse_str(src, opts) {
            Ok(_) => println!("recover {src:?} => OK"),
            Err(e) => println!("recover {src:?} => ERR {}", e.message),
        }
    }
}
