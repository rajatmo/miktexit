//! miktexit-cli: equations from the command line, for scripts and for
//! programs that would rather start a process than link a library.

use miktexit_embed::{check, picture, preamble, source, Error, Format, MikTex, PictureOptions, Style};
use std::io::Read;
use std::process::ExitCode;

const USAGE: &str = "\
miktexit-cli: typeset LaTeX equations with MiKTeX or TeX Live

  miktexit-cli render (LATEX | --file FILE | -) --out FILE [options]
      --format NAME    pdf svg png jpg tiff bmp eps dvi tex (default: from --out)
      --size PT        font size of the result (default 10)
      --dpi N          resolution of image formats (default 300)
      --inline         set a formula without delimiters as $...$, not \\[...\\]
      --preamble FILE  LaTeX to put in the preamble: macros and packages
      --color RRGGBB   colour of the formula (default black)
      --background RRGGBB
                       colour behind it (default transparent)
      --json           describe the result as JSON instead of 'WIDTH HEIGHT'
      Prints the size at which to place the picture, in points.

  miktexit-cli source FILE     print the LaTeX stored in a picture
  miktexit-cli preamble FILE   print the preamble stored with it, if any
  miktexit-cli check (LATEX | --file FILE | -)
                               list what the editor does not understand
  miktexit-cli formats         list formats; '*' marks those that keep the LaTeX

Exit status: 0 done, 1 bad usage or file error, 2 LaTeX error, 4 nothing found.";

/// A failure, with the exit status it maps to.
struct Failure(u8, String);

fn usage(message: impl Into<String>) -> Failure {
    Failure(1, format!("{}\n\n{USAGE}", message.into()))
}

fn file_error(what: &str, path: &str, e: std::io::Error) -> Failure {
    Failure(1, format!("cannot {what} {path}: {e}"))
}

/// The arguments after the subcommand.
struct Args(std::vec::IntoIter<String>);

impl Args {
    fn value(&mut self, flag: &str) -> Result<String, Failure> {
        self.0.next().ok_or_else(|| usage(format!("{flag} needs a value")))
    }

    /// `RRGGBB`, with or without a leading `#`.
    fn colour(&mut self, flag: &str) -> Result<[u8; 3], Failure> {
        let text = self.value(flag)?;
        let hex = text.trim_start_matches('#');
        let part = |i: usize| hex.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (hex.len(), part(0), part(2), part(4)) {
            (6, Some(r), Some(g), Some(b)) => Ok([r, g, b]),
            _ => Err(usage(format!("{flag}: '{text}' is not a colour like c81e1e"))),
        }
    }

    fn number(&mut self, flag: &str) -> Result<f32, Failure> {
        let text = self.value(flag)?;
        text.parse().ok().filter(|n: &f32| *n > 0.0).ok_or_else(|| usage(format!("{flag}: '{text}' is not a size")))
    }
}

/// Where the LaTeX comes from: an argument, a file, or standard input.
fn read_latex(literal: Option<String>, file: Option<String>) -> Result<String, Failure> {
    match (literal.as_deref(), file) {
        (Some("-"), None) => {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).map_err(|e| file_error("read", "standard input", e))?;
            Ok(text)
        }
        (Some(text), None) => Ok(text.to_string()),
        (None, Some(path)) => std::fs::read_to_string(&path).map_err(|e| file_error("read", &path, e)),
        (None, None) => Err(usage("no LaTeX given")),
        (Some(_), Some(_)) => Err(usage("give the LaTeX or --file, not both")),
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn render(mut args: Args) -> Result<(), Failure> {
    let (mut literal, mut file, mut out, mut format, mut json) = (None, None, None, None, false);
    let mut options = PictureOptions::default();
    while let Some(arg) = args.0.next() {
        match arg.as_str() {
            "--file" => file = Some(args.value("--file")?),
            "--out" | "-o" => out = Some(args.value("--out")?),
            "--format" => {
                let name = args.value("--format")?;
                format = Some(Format::from_extension(&name).ok_or_else(|| usage(format!("unknown format '{name}'")))?);
            }
            "--size" => options.font_pt = args.number("--size")?,
            "--dpi" => options.dpi = args.number("--dpi")?,
            "--inline" => options.style = Style::Inline,
            "--display" => options.style = Style::Display,
            "--preamble" => {
                let path = args.value("--preamble")?;
                options.tex.preamble = std::fs::read_to_string(&path).map_err(|e| file_error("read", &path, e))?;
            }
            "--color" | "--colour" => options.tex.color = Some(args.colour(&arg)?),
            "--background" => options.tex.background = Some(args.colour(&arg)?),
            "--json" => json = true,
            _ if literal.is_none() => literal = Some(arg),
            _ => return Err(usage(format!("unexpected argument '{arg}'"))),
        }
    }
    let out = out.ok_or_else(|| usage("--out FILE is required"))?;
    let by_name = std::path::Path::new(&out).extension().and_then(|e| e.to_str()).and_then(Format::from_extension);
    options.format = format.or(by_name).ok_or_else(|| usage("cannot tell the format from --out; add --format"))?;

    let latex = read_latex(literal, file)?;
    let made = picture(&MikTex, &latex, &options).map_err(|e| match e {
        Error::Latex(_) => Failure(2, e.to_string()),
        _ => Failure(1, e.to_string()),
    })?;
    std::fs::write(&out, &made.bytes).map_err(|e| file_error("write", &out, e))?;
    if json {
        println!(
            "{{\"file\":{},\"format\":{},\"width_pt\":{},\"height_pt\":{},\"latex\":{}}}",
            json_string(&out),
            json_string(made.format.extension()),
            made.width_pt,
            made.height_pt,
            json_string(&made.latex)
        );
    } else {
        println!("{} {}", made.width_pt, made.height_pt);
    }
    Ok(())
}

fn run() -> Result<(), Failure> {
    let mut all: Vec<String> = std::env::args().skip(1).collect();
    if all.is_empty() {
        return Err(usage("no command given"));
    }
    let command = all.remove(0);
    let mut args = Args(all.into_iter());
    match command.as_str() {
        "render" => render(args),
        "source" => {
            let path = args.value("source")?;
            let bytes = std::fs::read(&path).map_err(|e| file_error("read", &path, e))?;
            let latex = source(&bytes).ok_or_else(|| Failure(4, format!("{path} carries no LaTeX")))?;
            println!("{latex}");
            Ok(())
        }
        "preamble" => {
            let path = args.value("preamble")?;
            let bytes = std::fs::read(&path).map_err(|e| file_error("read", &path, e))?;
            let text = preamble(&bytes).ok_or_else(|| Failure(4, format!("{path} carries no preamble")))?;
            println!("{text}");
            Ok(())
        }
        "check" => {
            let (mut literal, mut file) = (None, None);
            while let Some(arg) = args.0.next() {
                match arg.as_str() {
                    "--file" => file = Some(args.value("--file")?),
                    _ => literal = Some(arg),
                }
            }
            let warnings = check(&read_latex(literal, file)?);
            for w in &warnings {
                println!("{w}");
            }
            if warnings.is_empty() {
                Ok(())
            } else {
                Err(Failure(4, String::new()))
            }
        }
        "formats" => {
            for f in Format::ALL {
                let mark = if miktexit_embed::keeps_source(f) { '*' } else { ' ' };
                println!("{mark} {:<5} {}: {}", f.extension(), f.label(), f.description());
            }
            Ok(())
        }
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(usage(format!("unknown command '{other}'"))),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure(code, message)) => {
            if !message.is_empty() {
                eprintln!("{message}");
            }
            ExitCode::from(code)
        }
    }
}
