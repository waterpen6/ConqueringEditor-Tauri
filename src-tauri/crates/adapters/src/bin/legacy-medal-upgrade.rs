use std::{fs, io::Write, path::PathBuf};

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    assert_eq!(args.len(), 1, "legacy-medal-upgrade <new-output-xml>");
    let output = PathBuf::from(&args[0]);
    let mut rules = domain::CanonicalMedalRules::remake_defaults();
    for medal in &mut rules.medals {
        if let domain::CanonicalMedal::AirForce { levels, .. } = medal {
            for level in levels { level.air_no_cooldown = false; }
        }
    }
    let generated = adapters::generate_medal_rules(&rules).expect("verified complete medal rules");
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&output).expect("new output");
    file.write_all(&generated.bytes).expect("write");
    file.sync_all().expect("flush");
    assert_eq!(fs::read(&output).unwrap(), generated.bytes);
    println!("{}: six medals, eighteen levels and fifteen commander ranks verified", output.display());
}
