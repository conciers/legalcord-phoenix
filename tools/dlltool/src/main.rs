use ar_archive_writer::{COFFShortExport, MachineTypes, write_import_library};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let get = |flag: &str| args.iter().position(|a| a == flag).map(|i| args[i + 1].clone()).unwrap();
    let def = std::fs::read_to_string(get("-d")).unwrap();
    let exports: Vec<_> = def
        .lines()
        .skip_while(|l| l.trim() != "EXPORTS")
        .skip(1)
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let mut words = l.split_whitespace();
            let name = words.next().unwrap().to_owned();
            let ordinal = words.next().and_then(|w| w.strip_prefix('@')).map(|w| w.parse().unwrap());
            COFFShortExport {
                name, ext_name: None, symbol_name: None, import_name: None, export_as: None,
                ordinal: ordinal.unwrap_or(0), noname: ordinal.is_some(), data: false, private: false, constant: false,
            }
        })
        .collect();
    let mut out = std::io::Cursor::new(Vec::new());
    write_import_library(&mut out, &get("-D"), &exports, MachineTypes::AMD64, true, false, &[]).unwrap();
    std::fs::write(get("-l"), out.into_inner()).unwrap();
}
