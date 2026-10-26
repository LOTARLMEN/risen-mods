//! Read-only probe of mounted compiled_combatspecies.bin: document titles, classes, names and
//! the style/move/FightAI object lists of each species' class data (gCCombatSpecies::OnRead).
use risen_formats::{
    archive::Archive,
    bin_io::Reader,
    props::{ClassData, PropertyObject},
    vfs::GameVfs,
};

fn string_prop(o: &PropertyObject, strings: &[String], name: &str) -> String {
    let Some(p) = o.body.as_ref().and_then(|b| b.props.get(strings, name)) else {
        return "-".into();
    };
    match p.value[..] {
        [a, b] if strings[p.ty.0 as usize] == "bCString" => strings[u16::from_le_bytes([a, b]) as usize].clone(),
        _ => format!("{:02x?}", p.value),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let game = std::env::args().nth(1).ok_or("combat_species_probe GAME")?;
    let vfs = GameVfs::open(&game)?;
    let entry = vfs.find("data/compiled/library", "compiled_combatspecies.bin")?;
    let archive = Archive::read(&vfs.read(entry)?)?;
    let strings = &archive.strings;
    println!(
        "archive v{} table v{} strings {}",
        archive.version,
        archive.table_version,
        strings.len()
    );
    let mut r = Reader::new(&archive.body);
    println!(
        "magic {:?} flag {}",
        String::from_utf8_lossy(r.bytes(4)?),
        r.u8()?
    );
    let n = r.u32()? as usize;
    let mut titles = Vec::new();
    for _ in 0..n {
        let stamp = r.bytes(8)?.to_vec();
        titles.push((strings[r.u16()? as usize].clone(), stamp));
    }
    for (title, _) in &titles {
        let o = PropertyObject::read(&mut r, strings)?;
        let b = o.body.as_ref().ok_or("empty species")?;
        let names: Vec<_> = b
            .props
            .list
            .iter()
            .map(|p| strings[p.name.0 as usize].as_str())
            .collect();
        println!(
            "{title}\t{}\tv{}\t{} props: {}",
            o.class(strings),
            b.class_version,
            names.len(),
            names.join(",")
        );
        let ClassData::Raw(data) = &b.data else { return Err("species class data".into()) };
        let mut c = Reader::new(data);
        let version = c.u16()?;
        for list in ["styles", "moves", "fight_ais"] {
            let count = c.u32()?;
            let mut items = Vec::new();
            for _ in 0..count {
                let item = PropertyObject::read(&mut c, strings)?;
                items.push(format!("{}:{}", item.class(strings), string_prop(&item, strings, "Name")));
            }
            if list != "moves" {
                println!("  {list} v{version} {count}: {}", items.join(" "));
            } else {
                println!("  {list} v{version} {count}");
            }
        }
        if c.remaining() != 0 {
            return Err(format!("{title}: {} class bytes left", c.remaining()).into());
        }
    }
    println!("remaining {}", r.remaining());
    Ok(())
}
