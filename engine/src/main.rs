//! dcc-builder — the DCC engine: builds, signs and prints Digital Calibration Certificates
//! (PTB DCC v3.3.0) from the Excel data-entry template or from TOML job files.

#![forbid(unsafe_code)]

mod expr;
mod html;
mod model;
mod pdf;
mod resolve;
mod sign;
mod units;
mod xlsx;
mod xml;

use resolve::Level;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const TEMPLATE: &str = include_str!("../examples/dmm.toml");

fn usage() -> ! {
    eprintln!(
        "dcc-builder {} — Digital Calibration Certificate engine (PTB DCC 3.3.0)

USAGE:
  dcc-builder check <file>...                 check an Excel template (.xlsx) or job (.toml); write nothing
  dcc-builder build <file>... [options]        write the DCC (.xml) and, on request, PDF / HTML
      --pdf                                   also write the certificate PDF
      --html                                  also write an HTML copy
      --sign --key <key.pem> --cert <cert.pem>
                                              sign the DCC (XAdES-BES, RSA-SHA256). Password-protected keys:
                                              set DCC_KEY_PASSWORD
      --out-dir <dir>                         where to write (default: next to the input)
      -o <out.xml>                            exact output file (single input only)
  dcc-builder verify <cert.xml>               verify a DCC signed by dcc-builder
  dcc-builder validate <cert.xml> --xsd <dcc.xsd>   schema check with xmllint
  dcc-builder new > job.toml                  example TOML job

Output files are named after the certificate number, e.g. EL-2026-01234.xml / .pdf",
        env!("CARGO_PKG_VERSION")
    );
    exit(2)
}

struct Opts {
    write: bool,
    html: bool,
    pdf: bool,
    signer: Option<sign::Signer>,
    out: Option<PathBuf>,
    out_dir: Option<PathBuf>,
}

fn safe_name(id: &str) -> String {
    let s: String = id
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' || c == ' ' { c } else { '-' })
        .collect();
    let s = s.trim_matches(|c: char| c == '.' || c == '-' || c == ' ').to_string();
    if s.is_empty() { "DCC".into() } else { s }
}

/// Load a job from a TOML job file or from the DCC Excel template (.xlsx/.xlsm).
fn load_job(path: &Path) -> Result<model::Job, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "xlsx" || ext == "xlsm" {
        let x = xlsx::read(path)?;
        for w in &x.warnings {
            eprintln!("{}: warning: {w}", path.display());
        }
        eprintln!("{}: Excel template version {}", path.display(), x.template_version);
        return Ok(x.job);
    }
    let src = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    toml::from_str(&src).map_err(|e| e.to_string())
}

/// Returns true if the job built without errors.
fn process(path: &Path, o: &Opts) -> bool {
    let job = match load_job(path) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("{}: error: {e}", path.display());
            return false;
        }
    };
    let (cert, diags) = resolve::resolve(&job);
    for d in &diags.0 {
        let lv = if d.level == Level::Error { "error" } else { "warning" };
        eprintln!("{}: {lv}: {}: {}", path.display(), d.at, d.msg);
    }
    let errs = diags.0.iter().filter(|d| d.level == Level::Error).count();
    debug_assert_eq!(errs > 0, diags.has_errors());
    let warns = diags.0.len() - errs;
    if errs > 0 {
        eprintln!("{}: {errs} error(s), {warns} warning(s) — nothing written", path.display());
        return false;
    }
    if !o.write {
        eprintln!("{}: OK ({warns} warning(s))", path.display());
        return true;
    }
    let mut xml_text = xml::emit(&cert);
    // XML 1.0 forbids most control characters; refuse rather than silently alter certificate text.
    if let Some(bad) = xml_text
        .chars()
        .find(|&c| (c < ' ' && c != '\t' && c != '\n' && c != '\r') || c == '\u{FFFE}' || c == '\u{FFFF}')
    {
        eprintln!(
            "{}: error: a text field contains control character U+{:04X}, which XML does not allow — nothing written",
            path.display(),
            bad as u32
        );
        return false;
    }
    let mut sig_note: Option<pdf::SigNote> = None;
    if let Some(s) = &o.signer {
        match s.sign(&xml_text) {
            Ok(signed) => {
                sig_note = Some(pdf::SigNote {
                    subject: s.info.subject.clone(),
                    issuer: s.info.issuer.clone(),
                    serial: s.info.serial.clone(),
                    time: signed.signing_time.clone(),
                });
                xml_text = signed.xml;
            }
            Err(e) => {
                eprintln!("{}: error: {e} — nothing written", path.display());
                return false;
            }
        }
    }
    let xml_path = match &o.out {
        Some(p) => p.clone(),
        None => {
            let dir = o.out_dir.clone().unwrap_or_else(|| path.parent().map(Path::to_path_buf).unwrap_or_default());
            dir.join(format!("{}.xml", safe_name(&job.core.id)))
        }
    };
    let pdf_path = xml_path.with_extension("pdf");
    let html_path = xml_path.with_extension("html");
    if o.signer.is_some() && (xml_path.exists() || (o.pdf && pdf_path.exists())) {
        eprintln!(
            "{}: error: {} already exists. An issued certificate is never overwritten; an amendment needs a new certificate number (ISO/IEC 17025 7.8.8). Nothing written.",
            path.display(),
            xml_path.display()
        );
        return false;
    }
    // Produce every output in memory first: either all files are written or none.
    let pdf_bytes = if o.pdf {
        let xml_name = xml_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match pdf::emit(&cert, sig_note.as_ref(), &xml_name, &xml_text) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("{}: error: PDF: {e} — nothing written", path.display());
                return false;
            }
        }
    } else {
        None
    };
    let html_text = if o.html { Some(html::emit(&cert)) } else { None };
    if let Some(dir) = xml_path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut files: Vec<(&Path, &[u8])> = vec![(xml_path.as_path(), xml_text.as_bytes())];
    if let Some(b) = &pdf_bytes {
        files.push((pdf_path.as_path(), b.as_slice()));
    }
    if let Some(h) = &html_text {
        files.push((html_path.as_path(), h.as_bytes()));
    }
    for (p, data) in &files {
        if let Err(e) = std::fs::write(p, data) {
            eprintln!("{}: error: {e}", p.display());
            return false;
        }
    }
    eprintln!(
        "{} -> {}{} ({warns} warning(s))",
        path.display(),
        xml_path.display(),
        if sig_note.is_some() { " [signed]" } else { " [unsigned]" }
    );
    for (p, _) in files.iter().skip(1) {
        eprintln!("{} -> {}", path.display(), p.display());
    }
    true
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };
    let rest = &args[1..];
    match cmd.as_str() {
        "new" => print!("{TEMPLATE}"),
        "check" | "build" => {
            let mut files = vec![];
            let (mut html_too, mut pdf_too, mut do_sign) = (false, false, false);
            let (mut key, mut certf, mut out, mut out_dir): (Option<PathBuf>, Option<PathBuf>, Option<PathBuf>, Option<PathBuf>) = (None, None, None, None);
            let mut i = 0;
            let next = |i: &mut usize| -> PathBuf {
                *i += 1;
                PathBuf::from(rest.get(*i).unwrap_or_else(|| usage()))
            };
            while i < rest.len() {
                match rest[i].as_str() {
                    "--html" => html_too = true,
                    "--pdf" => pdf_too = true,
                    "--sign" => do_sign = true,
                    "--key" => key = Some(next(&mut i)),
                    "--cert" => certf = Some(next(&mut i)),
                    "-o" => out = Some(next(&mut i)),
                    "--out-dir" => out_dir = Some(next(&mut i)),
                    f if f.starts_with("--") => {
                        eprintln!("error: unknown option {f}");
                        usage();
                    }
                    f => files.push(PathBuf::from(f)),
                }
                i += 1;
            }
            if files.is_empty() {
                usage();
            }
            if out.is_some() && files.len() > 1 {
                eprintln!("error: -o works with a single input file");
                exit(2);
            }
            let write = cmd == "build";
            let signer = if do_sign {
                if !write {
                    eprintln!("error: --sign is for build");
                    exit(2);
                }
                let (Some(k), Some(c)) = (key, certf) else {
                    eprintln!("error: --sign needs --key <key.pem> and --cert <cert.pem>");
                    exit(2)
                };
                match sign::Signer::load(&k, &c) {
                    Ok(s) => {
                        eprintln!("signing as: {} (certificate {}, valid until {})", s.info.subject, s.info.serial, s.info.not_after);
                        Some(s)
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        exit(1)
                    }
                }
            } else {
                None
            };
            let o = Opts { write, html: html_too, pdf: pdf_too, signer, out, out_dir };
            let ok = files.iter().filter(|f| process(f, &o)).count();
            if ok != files.len() {
                exit(1);
            }
        }
        "verify" => {
            let Some(f) = rest.first() else { usage() };
            let xml = match std::fs::read_to_string(f) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{f}: error: {e}");
                    exit(1)
                }
            };
            match sign::verify(&xml) {
                Ok((info, time)) => {
                    println!("{f}: SIGNATURE VALID");
                    println!("  signed by : {}", info.subject);
                    println!("  issued by : {}", info.issuer);
                    println!("  serial    : {}", info.serial);
                    println!("  signed at : {time}");
                }
                Err(e) => {
                    println!("{f}: {e}");
                    exit(1)
                }
            }
        }
        "validate" => {
            let mut xml_file = None;
            let mut xsd = None;
            let mut i = 0;
            while i < rest.len() {
                if rest[i] == "--xsd" {
                    i += 1;
                    xsd = rest.get(i).cloned();
                } else {
                    xml_file = Some(rest[i].clone());
                }
                i += 1;
            }
            let (Some(x), Some(s)) = (xml_file, xsd) else { usage() };
            match Command::new("xmllint").args(["--noout", "--schema", &s, &x]).status() {
                Ok(st) => exit(st.code().unwrap_or(1)),
                Err(e) => {
                    eprintln!("error: could not run xmllint ({e}). Install libxml2 or validate with another XSD tool.");
                    exit(2)
                }
            }
        }
        "-h" | "--help" | "help" => usage(),
        "-V" | "--version" => println!("dcc-builder {}", env!("CARGO_PKG_VERSION")),
        _ => usage(),
    }
}
