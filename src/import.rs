//! Builds a resource pack with one sound event per song, from the player's own
//! files in `config/horizon_soundtrack/import/`. Nothing is downloaded and no
//! audio ships with the mod.

use crate::music::metadata::{prettify, split_label};
use crate::music::registry::IMPORT_NAMESPACE;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub const PACK_DIR: &str = "HSC Imported Music";
/// The subfolders of the import folder: the collection each file joins.
pub const FOLDERS: [&str; 3] = ["xbox360", "c418", "other"];
/// Minecraft 26.3's resource pack format in the pinned Horizon build.
const PACK_FORMAT: [u32; 2] = [97, 1];
/// How much of a file is read looking for its tags.
const HEADER_BYTES: u64 = 1 << 20;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub copied: usize,
    pub referenced: usize,
    /// Files left out, with why.
    pub skipped: Vec<String>,
}

pub fn import_dir(instance: &Path) -> PathBuf {
    instance.join("config/horizon_soundtrack/import")
}

/// Rebuilds the pack. `referenced` are files other packs already supply (id and
/// volume), which get an event but are not copied.
pub fn build(instance: &Path, referenced: &[(String, f64)]) -> io::Result<Report> {
    let source = import_dir(instance);
    for folder in FOLDERS {
        fs::create_dir_all(source.join(folder))?;
    }
    let pack = instance.join("resourcepacks").join(PACK_DIR);
    let assets = pack.join("assets").join(IMPORT_NAMESPACE);
    // The audio folder is the mod's own output: rebuild it from scratch so a
    // removed source file leaves the pack too.
    match fs::remove_dir_all(assets.join("sounds")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }

    let mut report = Report::default();
    let mut events = Map::new();
    let mut names = Map::new();
    let mut used = BTreeSet::new();

    for folder in FOLDERS {
        let mut files: Vec<PathBuf> = fs::read_dir(source.join(folder))?
            .map(|entry| entry.map(|e| e.path()))
            .collect::<io::Result<_>>()?;
        files.sort();
        for file in files {
            let shown = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if !file.is_file() {
                continue;
            }
            let is_ogg = file
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("ogg"));
            if !is_ogg {
                report.skipped.push(format!("{shown}: not an .ogg file"));
                continue;
            }
            let mut head = Vec::new();
            fs::File::open(&file)?
                .take(HEADER_BYTES)
                .read_to_end(&mut head)?;
            let Some(tags) = vorbis_tags(&head) else {
                report
                    .skipped
                    .push(format!("{shown}: not Ogg Vorbis audio"));
                continue;
            };
            let stem = file
                .file_stem()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (named_composer, named_title) = split_label(&stem);
            let title = tags.title.unwrap_or(named_title);
            let composer = tags.artist.or(named_composer);
            let slug = unique(&slug(&stem), &mut used);
            let event = format!("{folder}.{slug}");
            let target = assets.join("sounds").join(folder);
            fs::create_dir_all(&target)?;
            fs::copy(&file, target.join(format!("{slug}.ogg")))?;
            events.insert(
                event.clone(),
                sound(&format!("{IMPORT_NAMESPACE}:{folder}/{slug}"), 1.0),
            );
            let label = match composer {
                Some(composer) => format!("{composer} - {title}"),
                None => title,
            };
            names.insert(format!("{IMPORT_NAMESPACE}.track.{event}"), label.into());
            report.copied += 1;
        }
    }

    for (file, volume) in referenced {
        let path = file.split_once(':').map_or(file.as_str(), |(_, p)| p);
        let slug = unique(&slug(path), &mut used);
        let event = format!("pack.{slug}");
        events.insert(event.clone(), sound(file, *volume));
        let name = path.rsplit('/').next().unwrap_or(path);
        names.insert(
            format!("{IMPORT_NAMESPACE}.track.{event}"),
            prettify(name).into(),
        );
        report.referenced += 1;
    }

    fs::create_dir_all(assets.join("lang"))?;
    write_json(
        &pack.join("pack.mcmeta"),
        &json!({"pack": {
            "description": "Your music, imported by Horizon Soundtrack Control",
            "min_format": PACK_FORMAT,
            "max_format": PACK_FORMAT,
        }}),
    )?;
    write_json(&assets.join("sounds.json"), &Value::Object(events))?;
    write_json(&assets.join("lang/en_us.json"), &Value::Object(names))?;
    Ok(report)
}

fn sound(name: &str, volume: f64) -> Value {
    json!({"sounds": [{"name": name, "stream": true, "volume": volume}]})
}

fn write_json(path: &Path, value: &Value) -> io::Result<()> {
    fs::write(path, format!("{value:#}\n"))
}

/// A resource path segment: `[a-z0-9_]`.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let out = out.trim_end_matches('_');
    if out.is_empty() {
        "track".to_owned()
    } else {
        out.to_owned()
    }
}

fn unique(slug: &str, used: &mut BTreeSet<String>) -> String {
    let mut candidate = slug.to_owned();
    let mut n = 1;
    while !used.insert(candidate.clone()) {
        n += 1;
        candidate = format!("{slug}_{n}");
    }
    candidate
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Tags {
    title: Option<String>,
    artist: Option<String>,
}

/// The Vorbis comment tags of an Ogg stream, or `None` when the bytes are not
/// Ogg Vorbis. A comment packet cut off by the read limit keeps what it had.
fn vorbis_tags(bytes: &[u8]) -> Option<Tags> {
    let packets = ogg_packets(bytes, 2);
    if !packets.first()?.starts_with(b"\x01vorbis") {
        return None;
    }
    let mut tags = Tags::default();
    let Some(mut rest) = packets.get(1).and_then(|p| p.strip_prefix(b"\x03vorbis")) else {
        return Some(tags);
    };
    let take = |rest: &mut &[u8]| -> Option<Vec<u8>> {
        let (len, tail) = rest.split_first_chunk::<4>()?;
        let (field, tail) = tail.split_at_checked(u32::from_le_bytes(*len) as usize)?;
        *rest = tail;
        Some(field.to_vec())
    };
    if take(&mut rest).is_none() {
        return Some(tags);
    }
    let Some((count, tail)) = rest.split_first_chunk::<4>() else {
        return Some(tags);
    };
    rest = tail;
    for _ in 0..u32::from_le_bytes(*count) {
        let Some(field) = take(&mut rest) else {
            break;
        };
        let field = String::from_utf8_lossy(&field);
        let Some((key, value)) = field.split_once('=') else {
            continue;
        };
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if key.eq_ignore_ascii_case("title") {
            tags.title.get_or_insert_with(|| value.to_owned());
        } else if key.eq_ignore_ascii_case("artist") {
            tags.artist.get_or_insert_with(|| value.to_owned());
        }
    }
    Some(tags)
}

/// The first `want` packets of an Ogg stream; the last may be incomplete.
fn ogg_packets(mut bytes: &[u8], want: usize) -> Vec<Vec<u8>> {
    let mut packets = Vec::new();
    let mut packet = Vec::new();
    while packets.len() < want {
        let Some((header, rest)) = bytes.split_at_checked(27) else {
            break;
        };
        if !header.starts_with(b"OggS") {
            break;
        }
        let Some((lacing, mut body)) = rest.split_at_checked(usize::from(header[26])) else {
            break;
        };
        for &segment in lacing {
            let take = usize::from(segment).min(body.len());
            packet.extend_from_slice(&body[..take]);
            body = &body[take..];
            if segment < 255 && packets.len() < want {
                packets.push(std::mem::take(&mut packet));
            }
        }
        bytes = body;
    }
    if packets.len() < want && !packet.is_empty() {
        packets.push(packet);
    }
    packets
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One Ogg page per packet.
    fn ogg(packets: &[&[u8]]) -> Vec<u8> {
        let mut out = Vec::new();
        for packet in packets {
            let mut lacing = vec![255u8; packet.len() / 255];
            lacing.push((packet.len() % 255) as u8);
            out.extend_from_slice(b"OggS");
            out.extend_from_slice(&[0; 22]);
            out.push(lacing.len() as u8);
            out.extend_from_slice(&lacing);
            out.extend_from_slice(packet);
        }
        out
    }

    fn comments(fields: &[&str]) -> Vec<u8> {
        let mut out = b"\x03vorbis".to_vec();
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(fields.len() as u32).to_le_bytes());
        for field in fields {
            out.extend_from_slice(&(field.len() as u32).to_le_bytes());
            out.extend_from_slice(field.as_bytes());
        }
        out
    }

    #[test]
    fn tags_are_read_across_lacing_segments() {
        let long = format!("COMMENT={}", "x".repeat(600));
        let packet = comments(&[&long, "title=Shop", "ARTIST=C418"]);
        let tags = vorbis_tags(&ogg(&[b"\x01vorbis....", &packet])).unwrap();
        assert_eq!(tags.title.as_deref(), Some("Shop"));
        assert_eq!(tags.artist.as_deref(), Some("C418"));
        assert_eq!(vorbis_tags(b"ID3 not ogg"), None);
        assert_eq!(vorbis_tags(&ogg(&[b"OpusHead"])), None);
    }

    #[test]
    fn the_pack_has_one_event_per_song_and_drops_removed_ones() {
        let root = std::env::temp_dir().join(format!("hsc-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let xbox = import_dir(&root).join("xbox360");
        fs::create_dir_all(&xbox).unwrap();
        let audio = ogg(&[b"\x01vorbis", &comments(&[])]);
        fs::write(xbox.join("Someone - Menu Theme.ogg"), &audio).unwrap();
        fs::write(xbox.join("someone  menu theme.ogg"), &audio).unwrap();
        fs::write(xbox.join("notes.txt"), "hi").unwrap();
        let report = build(&root, &[("minecraft:music/xbox/extra".into(), 0.5)]).unwrap();
        assert_eq!((report.copied, report.referenced), (2, 1));
        assert_eq!(report.skipped, ["notes.txt: not an .ogg file"]);

        let assets = root.join("resourcepacks/HSC Imported Music/assets/hsc_import");
        let read = |file: &str| -> Value {
            serde_json::from_slice(&fs::read(assets.join(file)).unwrap()).unwrap()
        };
        let events = read("sounds.json");
        assert_eq!(events.as_object().unwrap().len(), 3);
        assert_eq!(
            events["pack.music_xbox_extra"]["sounds"][0]["name"],
            "minecraft:music/xbox/extra"
        );
        assert_eq!(
            read("lang/en_us.json")["hsc_import.track.xbox360.someone_menu_theme"],
            "Someone - Menu Theme"
        );
        assert!(
            assets
                .join("sounds/xbox360/someone_menu_theme.ogg")
                .exists()
        );

        fs::remove_file(xbox.join("Someone - Menu Theme.ogg")).unwrap();
        build(&root, &[]).unwrap();
        assert_eq!(read("sounds.json").as_object().unwrap().len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }
}
