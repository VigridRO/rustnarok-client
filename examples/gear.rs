//! Dev tool: `cargo run --example gear -- <data.grf or DATA.INI> [<item>[+refine][:grade][@place][/card...] ...]` adds up what
//! gear gives, as the Equipment Attributes window does. Without items it runs every item and set of the tables and
//! lists the calls no line shows.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Instant;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::gear::{Piece, Tables, Worn};

fn piece(text: &str) -> Piece {
    let mut cards = text.split('/');
    let mut piece = Piece { worn: 2, ..Default::default() };
    let mut field = '#';
    let mut digits = String::new();
    let mut take = |field: char, digits: &str| {
        let number: u32 = digits.parse().unwrap();
        match field {
            '#' => piece.id = number,
            '+' => piece.refine = number as u8,
            ':' => piece.grade = number as u8,
            _ => piece.worn = number,
        }
    };
    for character in cards.next().unwrap().chars() {
        if character.is_ascii_digit() {
            digits.push(character);
        } else {
            take(field, &digits);
            (field, digits) = (character, String::new());
        }
    }
    take(field, &digits);
    piece.cards = cards.map(|card| card.parse().unwrap()).collect();
    piece
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = Path::new(&args[0]);
    let mut grf = if args[0].to_lowercase().ends_with(".ini") { Grf::open_data_ini(path, None) } else { Grf::open(path) }.unwrap();
    grf.add_overlay(path.parent().unwrap());
    let started = Instant::now();
    let tables = Tables::load(&|file| grf.read(file)).unwrap();
    println!("loaded in {:?}", started.elapsed());
    let status = HashMap::from([(11, 250), (55, 60)]);
    let mut worn = Worn { status, job: 4252, ..Default::default() };
    let skill = |id: u32| format!("skill {id}");
    if args.len() > 1 {
        worn.pieces = args[1..].iter().map(|text| piece(text)).collect();
        let started = Instant::now();
        let totals = tables.totals(&worn, &skill);
        println!("added up in {:?}", started.elapsed());
        for line in totals.lines {
            println!("{:<9}{:>10}  {}{}", format!("{:?}", line.section), line.value, line.label, if line.good { "" } else { "  (worse)" });
        }
        println!("not shown: {:#?}", totals.strays);
        return;
    }
    let [items, sets] = tables.ids();
    println!("{} items, {} sets, the last set {:?}", items.len(), sets.len(), sets.last());
    let mut strays: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let one = |id: u32| Piece { id, worn: 2, refine: 15, grade: 4, ..Default::default() };
    for pieces in items.iter().map(|&id| vec![one(id)]).chain(sets.iter().map(|&set| tables.set_items(set).into_iter().map(one).collect())) {
        worn.pieces = pieces;
        for stray in tables.totals(&worn, &skill).strays {
            let name = stray.split('[').next().unwrap().to_owned();
            let entry = strays.entry(name).or_insert_with(|| (0, format!("{stray} from {}", worn.pieces[0].id)));
            entry.0 += 1;
        }
    }
    for (name, (count, first)) in strays {
        println!("{count:>6}  {name}: {first}");
    }
}
