//! Bounded reading of a study archive: ZIP directory, pieces and strict JSON.

use super::*;

pub(super) fn read_archive(bytes: &[u8]) -> Result<ReplayStudy> {
    read_archive_limited(bytes, MAX_UPLOAD_BYTES)
}

pub(super) fn read_archive_limited(bytes: &[u8], limit: usize) -> Result<ReplayStudy> {
    let mut pieces = unzip(bytes, limit)?;
    let manifest: Manifest = parse_piece(MANIFEST, &pieces.remove(MANIFEST).expect("fixed names"))?;
    if manifest.schema_version != VERSION {
        return Err(Problem::input(
            "schema_version",
            "version de dossier inconnue",
        ));
    }
    if manifest.sha256.len() != PIECES.len() {
        return Err(Problem::input(
            MANIFEST,
            "empreintes des cinq pièces requises",
        ));
    }
    for (name, value) in &pieces {
        if manifest
            .sha256
            .get(name)
            .is_none_or(|expected| *expected != digest(value))
        {
            return Err(Problem::input(name, "empreinte SHA-256 incorrecte"));
        }
    }
    let network: Network = parse_piece(PIECES[0], &pieces[PIECES[0]])?;
    let mut scenario: Scenario = parse_piece(PIECES[1], &pieces[PIECES[1]])?;
    validate_scenario(&scenario).map_err(|why| Problem::input(PIECES[1], why))?;
    // Written before the thermal relaxation became the default, a request without a storage
    // law was computed with the isothermal storage, as its model stamp says.
    explicit_pipe_storage(&mut scenario.request, PipeStorage::Isothermal)?;
    // Older scenarios omitted the lagged coupling. Resolve it before matching or replay,
    // leaving explicit values (including malformed ones) to the normal decoder.
    if let Some(Value::Object(solver)) = scenario.request.get_mut("solver_options") {
        solver
            .entry("composition_coupling")
            .or_insert_with(|| json!(gazflow_core::options::CompositionCoupling::Lagged));
    }
    let engine: Engine = parse_piece(PIECES[2], &pieces[PIECES[2]])?;
    validate_engine(&engine)?;
    let calendar: Calendar = parse_piece(PIECES[3], &pieces[PIECES[3]])?;
    let publication: Publication = parse_piece(PIECES[4], &pieces[PIECES[4]])?;
    let duration = duration(&scenario.request).map_err(|why| Problem::input(PIECES[1], why))?;
    validate_calendar(&calendar, &publication, duration)
        .map_err(|why| Problem::input("calendar.json / publication.json", why))?;
    Ok(ReplayStudy {
        network,
        scenario,
        calendar,
        publication,
    })
}

fn unzip(bytes: &[u8], limit: usize) -> Result<BTreeMap<String, Vec<u8>>> {
    let over_limit: fn() -> Problem = if limit == MAX_UPLOAD_BYTES {
        size_limit
    } else {
        match_size_limit
    };
    if bytes.len() > limit {
        return Err(over_limit());
    }
    check_zip_directory(bytes)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|why| Problem::input("study", why.to_string()))?;
    if archive.len() != ENTRY_COUNT {
        return Err(Problem::input(
            "study",
            "six noms de fichiers distincts requis",
        ));
    }
    let mut pieces = BTreeMap::new();
    let mut remaining = limit as u64;
    for index in 0..ENTRY_COUNT {
        let mut file = archive
            .by_index(index)
            .map_err(|why| Problem::input("study", why.to_string()))?;
        let name = file.name().to_owned();
        if (name != MANIFEST && !PIECES.contains(&name.as_str()))
            || file.name_raw() != name.as_bytes()
            || !file.is_file()
            || !matches!(
                file.compression(),
                CompressionMethod::Stored | CompressionMethod::Deflated
            )
        {
            return Err(Problem::input("study", "pièce ZIP non autorisée"));
        }
        let declared = file.size();
        if declared > remaining {
            return Err(over_limit());
        }
        let mut value = Vec::new();
        (&mut file)
            .take(remaining + 1)
            .read_to_end(&mut value)
            .map_err(|why| Problem::input(&name, why.to_string()))?;
        let actual = value.len() as u64;
        if actual > remaining {
            return Err(over_limit());
        }
        if actual != declared {
            return Err(Problem::input(&name, "taille de pièce ZIP incohérente"));
        }
        remaining -= actual;
        pieces.insert(name, value);
    }
    Ok(pieces)
}

// The ZIP reader indexes the directory by name. Check its physical entry
// count before opening it so duplicate names cannot disappear in that index.
fn check_zip_directory(bytes: &[u8]) -> Result<()> {
    const END_SIZE: usize = 22;
    const HEADER_SIZE: usize = 46;
    let invalid = || Problem::input("study", "répertoire ZIP32 invalide ou incompatible");
    let search_from = bytes.len().saturating_sub(END_SIZE + usize::from(u16::MAX));
    let (relative, end) = bytes[search_from..]
        .windows(END_SIZE)
        .enumerate()
        .rev()
        .find(|&(index, end)| {
            end.starts_with(b"PK\x05\x06")
                && search_from + index + END_SIZE + le16(&end[20..22]) == bytes.len()
        })
        .ok_or_else(invalid)?;
    if end[4..8] != [0; 4] || le16(&end[8..10]) != ENTRY_COUNT || le16(&end[10..12]) != ENTRY_COUNT
    {
        return Err(invalid());
    }
    let directory_end = search_from + relative;
    let offset = le32(&end[16..20]);
    if offset.checked_add(le32(&end[12..16])) != Some(directory_end) {
        return Err(invalid());
    }
    let mut directory = &bytes[offset..directory_end];
    for _ in 0..ENTRY_COUNT {
        let entry = directory.get(..HEADER_SIZE).ok_or_else(invalid)?;
        if !entry.starts_with(b"PK\x01\x02") {
            return Err(invalid());
        }
        let entry_size =
            HEADER_SIZE + le16(&entry[28..30]) + le16(&entry[30..32]) + le16(&entry[32..34]);
        directory = directory.get(entry_size..).ok_or_else(invalid)?;
    }
    if !directory.is_empty() {
        return Err(invalid());
    }
    Ok(())
}

fn le16(bytes: &[u8]) -> usize {
    usize::from(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn le32(bytes: &[u8]) -> usize {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize
}

pub(super) fn decode<T: DeserializeOwned>(field: &str, value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|why| Problem::input(field, why.to_string()))
}

fn parse_piece<T: DeserializeOwned>(name: &str, bytes: &[u8]) -> Result<T> {
    let UniqueJson(value) =
        serde_json::from_slice(bytes).map_err(|why| Problem::input(name, why.to_string()))?;
    decode(name, value)
}

struct UniqueJson(Value);

impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct JsonVisitor;

        impl<'de> Visitor<'de> for JsonVisitor {
            type Value = UniqueJson;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("JSON sans clé répétée")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = Map::new();
                while let Some((key, UniqueJson(value))) = map.next_entry::<String, UniqueJson>()? {
                    if values.insert(key.clone(), value).is_some() {
                        return Err(de::Error::custom(format!("clé en double : {key}")));
                    }
                }
                Ok(UniqueJson(Value::Object(values)))
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(UniqueJson(value)) = seq.next_element()? {
                    values.push(value);
                }
                Ok(UniqueJson(Value::Array(values)))
            }

            fn visit_bool<E: de::Error>(self, value: bool) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::Bool(value)))
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(value)))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(value)))
            }

            fn visit_f64<E: de::Error>(self, value: f64) -> std::result::Result<Self::Value, E> {
                serde_json::Number::from_f64(value)
                    .map(|number| UniqueJson(Value::Number(number)))
                    .ok_or_else(|| E::custom("nombre non fini"))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(value)))
            }

            fn visit_unit<E: de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::Null))
            }
        }

        deserializer.deserialize_any(JsonVisitor)
    }
}
