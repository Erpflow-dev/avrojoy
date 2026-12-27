//! The packed fonts: attached to the end of a Setup, or beside the installed program as `fonts.pack`.
//! `tools/setup.py` writes them: a first line, one line for each file (kind, family, file, size, packed size),
//! an empty line, the packed files. A Setup ends with the length of the program and a mark.

use avrojoy_text::codes::Kind;
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;
use std::fs::File;
use std::io::{BufRead, BufReader, Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct Face {
    pub file: String,
    pub size: u32,
    packed: u32,
    at: u64,
}

pub struct Family {
    pub name: String,
    pub kind: Kind,
    pub faces: Vec<Face>,
}

pub struct Pack {
    file: PathBuf,
    pub families: Vec<Family>,
    /// The licences and the Word add-ons.
    pub others: Vec<Face>,
}

const FIRST: &str = "AVROJOY FONTS 1\n";
const MARK: &[u8] = b"AVROJOY1";

fn damaged() -> Error {
    Error::new(ErrorKind::InvalidData, "The font file is damaged")
}

impl Pack {
    /// Reads only the list. `start`: where the pack begins in the file.
    pub fn open(path: &Path, start: u64) -> Result<Pack> {
        let mut file = File::open(path)?;
        let end = file.metadata()?.len();
        file.seek(SeekFrom::Start(start))?;
        let mut list = BufReader::new(file.take(1 << 20));
        let mut line = String::new();
        let mut at = start + list.read_line(&mut line)? as u64;
        if line != FIRST {
            return Err(damaged());
        }
        let mut rows = Vec::new();
        loop {
            line.clear();
            at += list.read_line(&mut line)? as u64;
            if line == "\n" {
                break;
            }
            rows.push(line.strip_suffix('\n').ok_or_else(damaged)?.to_string());
        }
        let mut pack = Pack { file: path.to_path_buf(), families: Vec::new(), others: Vec::new() };
        for row in rows {
            let parts: Vec<&str> = row.split('\t').collect();
            let [kind, family, file, size, packed] = parts[..] else { return Err(damaged()) };
            let number = |text: &str| text.parse::<u32>().map_err(|_| damaged());
            let face = Face { file: file.to_string(), size: number(size)?, packed: number(packed)?, at };
            at += face.packed as u64;
            if at > end || !plain(file) {
                return Err(damaged());
            }
            let kind = match kind {
                "unicode" => Kind::Unicode,
                "bijoy" => Kind::Bijoy,
                "text" | "word" => {
                    pack.others.push(face);
                    continue;
                }
                _ => return Err(damaged()),
            };
            match pack.families.last_mut().filter(|f| f.name == family) {
                Some(f) => f.faces.push(face),
                None => pack.families.push(Family { name: family.to_string(), kind, faces: vec![face] }),
            }
        }
        Ok(pack)
    }

    /// The unpacked file. Damage is always an error, never half a file.
    pub fn load(&self, face: &Face) -> Result<Vec<u8>> {
        let mut file = File::open(&self.file)?;
        file.seek(SeekFrom::Start(face.at))?;
        let mut packed = vec![0; face.packed as usize];
        file.read_exact(&mut packed)?;
        let data = decompress_to_vec_zlib_with_limit(&packed, face.size as usize).map_err(|_| damaged())?;
        if data.len() == face.size as usize { Ok(data) } else { Err(damaged()) }
    }
}

/// A file name that cannot lead out of its folder.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c))
}

/// The length of the program in front of the pack, when this file is a Setup.
pub fn attached(exe: &Path) -> Option<u64> {
    let mut file = File::open(exe).ok()?;
    let end = file.seek(SeekFrom::End(-16)).ok()?;
    let mut last = [0; 16];
    file.read_exact(&mut last).ok()?;
    let length = u64::from_le_bytes(last[..8].try_into().unwrap());
    (&last[8..] == MARK && length < end).then_some(length)
}

/// Is this a Setup whose end is missing? Then the file goes on after the program, without the mark.
pub fn cut_off(exe: &Path) -> bool {
    let end_of_program = || -> Result<u64> {
        let mut head = [0; 4096]; // far more than the head of our program needs
        File::open(exe)?.read_exact(&mut head)?;
        let number = |at: usize, bytes: usize| head.get(at..at + bytes).map(|b| b.iter().rev().fold(0, |n, &b| n << 8 | b as usize)).ok_or_else(damaged);
        let start = number(60, 4)?;
        if number(start, 4)? != 0x4550 {
            return Err(damaged()); // not "PE"
        }
        let list = start + 24 + number(start + 20, 2)?;
        let ends = (0..number(start + 6, 2)?).map(|i| Ok((number(list + 40 * i + 20, 4)? + number(list + 40 * i + 16, 4)?) as u64));
        Ok(ends.collect::<Result<Vec<_>>>()?.into_iter().max().unwrap_or(0))
    };
    end_of_program().is_ok_and(|end| std::fs::metadata(exe).is_ok_and(|m| m.len() > end))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

    /// A pack as `tools/setup.py` writes it.
    pub fn make(files: &[(&str, &str, &str, &[u8])]) -> Vec<u8> {
        let (mut head, mut body) = ("AVROJOY FONTS 1\n".to_string(), Vec::new());
        for (kind, family, file, data) in files {
            let packed = miniz_oxide::deflate::compress_to_vec_zlib(data, 9);
            head += &format!("{kind}\t{family}\t{file}\t{}\t{}\n", data.len(), packed.len());
            body.extend(packed);
        }
        [(head + "\n").into_bytes(), body].concat()
    }

    /// The list of a pack with these kinds and families. The files in it are no fonts, and gone.
    pub fn pack(families: &[(&str, &str)]) -> Pack {
        let files: Vec<_> = families.iter().enumerate().map(|(i, (kind, family))| (*kind, *family, format!("{i}.ttf"))).collect();
        let files: Vec<_> = files.iter().map(|(kind, family, file)| (*kind, *family, file.as_str(), b"no font".as_slice())).collect();
        Pack::open(&Temp::new(&make(&files)).0, 0).unwrap()
    }

    /// The pack behind a made-up program: a Setup.
    pub fn setup(program: &[u8], pack: &[u8]) -> Vec<u8> {
        [program, pack, &(program.len() as u64).to_le_bytes(), b"AVROJOY1"].concat()
    }

    /// A file of its own for each test, gone at the end.
    struct Temp(PathBuf);

    impl Temp {
        fn new(data: &[u8]) -> Temp {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let file = std::env::temp_dir().join(format!("avrojoy-pack-{}-{}", std::process::id(), NEXT.fetch_add(1, Relaxed)));
            std::fs::write(&file, data).unwrap();
            Temp(file)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    const FILES: [(&str, &str, &str, &[u8]); 4] =
        [("bijoy", "SutonnyMJ", "a.ttf", b"plain"), ("bijoy", "SutonnyMJ", "b.ttf", b"bold"), ("unicode", "Mukti", "c.ttf", b"mukti"), ("text", "", "Licences.txt", b"free")];

    #[test]
    fn reads_every_file() {
        // Two styles of one family stay together, in the order of the pack.
        let t = Temp::new(&[b"in front".to_vec(), make(&FILES)].concat());
        let p = Pack::open(&t.0, 8).unwrap();
        assert_eq!(p.families.iter().map(|f| (f.name.as_str(), f.kind, f.faces.len())).collect::<Vec<_>>(), [("SutonnyMJ", Kind::Bijoy, 2), ("Mukti", Kind::Unicode, 1)]);
        assert_eq!(p.load(&p.families[0].faces[1]).unwrap(), b"bold");
        assert_eq!(p.families[0].faces[1].size, 4);
        assert_eq!((p.others[0].file.as_str(), p.load(&p.others[0]).unwrap()), ("Licences.txt", b"free".to_vec()));
    }

    /// Everything in the pack, or an error.
    fn everything(data: &[u8]) -> Result<Vec<Vec<u8>>> {
        let t = Temp::new(data);
        let p = Pack::open(&t.0, 0)?;
        p.families.iter().flat_map(|f| &f.faces).chain(&p.others).map(|f| p.load(f)).collect()
    }

    #[test]
    fn damage_is_an_error_and_never_a_crash() {
        let data = make(&FILES);
        let good = everything(&data).unwrap();
        for end in 0..data.len() {
            assert!(everything(&data[..end]).is_err(), "cut off after {end}");
        }
        let body = data.windows(2).position(|w| w == b"\n\n").unwrap() + 2;
        for at in body..data.len() {
            let mut bad = data.clone();
            bad[at] ^= 0x10;
            // Some bits of zlib mean nothing. What comes out must be right all the same.
            assert!(everything(&bad).is_ok_and(|all| all == good) || everything(&bad).is_err(), "changed at {at}");
        }
        assert!(everything(&[&data[..data.len() - 1], b"\0"].concat()).is_err(), "a wrong checksum");
        let one = make(&FILES[..1]);
        let head = one.windows(2).position(|w| w == b"\n\n").unwrap() + 2;
        let huge = String::from_utf8_lossy(&one[..head]).replace("\t5\t", "\t4294967295\t");
        assert!(huge.contains("4294967295") && everything(&[huge.as_bytes(), &one[head..]].concat()).is_err());
        for bad in ["", "AVROJOY FONTS 2\n\n", "AVROJOY FONTS 1\nunicode\tA\ta.ttf\t5\n\n", "AVROJOY FONTS 1\nother\tA\ta.ttf\t0\t0\n\n"] {
            assert!(everything(bad.as_bytes()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn file_names_stay_inside_the_folder() {
        for bad in [r"..\x.ttf", "a/b.ttf", r"C:\x.ttf", "x.ttf:y", "", "..", ".", "ক.ttf"] {
            assert!(everything(&make(&[("unicode", "A", bad, b"x")])).is_err(), "{bad}");
        }
        assert!(everything(&make(&[("unicode", "A", "Mukti_1.99 (x).ttf", b"x")])).is_err());
        assert!(everything(&make(&[("unicode", "A", "Mukti_1.99-PR x.ttf", b"x")])).is_ok());
    }

    #[test]
    fn only_a_setup_has_a_pack_attached() {
        let pack = make(&FILES);
        let length = |data: &[u8]| attached(&Temp::new(data).0);
        assert_eq!(length(b"program"), None);
        assert_eq!(length(&[0; 1000]), None);
        assert_eq!(length(&setup(b"program", &pack)), Some(7));
        assert_eq!(length(&[b"program".as_slice(), &pack, &9999u64.to_le_bytes(), b"AVROJOY1"].concat()), None);
        assert_eq!(length(&[b"program".as_slice(), &pack, &u64::MAX.to_le_bytes(), b"AVROJOY1"].concat()), None);
        assert_eq!(attached(Path::new(r"Z:\not there")), None);
    }

    #[test]
    fn a_download_that_broke_off() {
        let own = std::env::current_exe().unwrap();
        assert!(!cut_off(&own), "a program alone is complete");
        let whole = setup(&std::fs::read(&own).unwrap(), &make(&[("text", "", "Licences.txt", b"free")]));
        for missing in [1, 16, 40] {
            let file = Temp::new(&whole[..whole.len() - missing]);
            assert_eq!((attached(&file.0), cut_off(&file.0)), (None, true), "{missing}");
        }
        assert!(!cut_off(&Temp::new(b"no program").0));
    }
}
